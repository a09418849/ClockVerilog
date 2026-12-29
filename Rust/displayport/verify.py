"""Build ClockVerilog and run optional, external HDL tools on the two-lane profile."""
import argparse
import re
import subprocess
import tempfile
from pathlib import Path
from make_codec import generate

ROOT = Path(__file__).resolve().parent
OUT = ROOT.parent / 'build/displayport'
CV = ROOT.parent / 'target/release/clockverilog'
RTL = OUT / 'displayport.v'


def run(args, cwd=OUT, log=None, simulation=False):
    p = subprocess.run([str(x) for x in args], cwd=cwd, stdout=subprocess.PIPE,
                       stderr=subprocess.STDOUT, text=True, timeout=300)
    if log:
        (OUT / log).write_text(p.stdout)
    if p.returncode or (simulation and 'PASS ' not in p.stdout):
        raise SystemExit('Failed: ' + ' '.join(map(str, args)) + '\n' + p.stdout[-5000:])
    if simulation:
        print('\n'.join(x for x in p.stdout.splitlines() if x.startswith('PASS')), flush=True)


def extract(src, names, dest):
    # The user supplies the original checkout. Keep its functions strictly temporary.
    functions = re.findall(r'(?ms)^function\b.*?^endfunction\b', src.read_text())
    with dest.open('w') as f:
        for name in names:
            match, = [x for x in functions if re.search(r'\b'+name+r'\s*\(', x.split(';')[0])]
            print(match, file=f)


def simulate(name, work, ref=None):
    args = ['iverilog', '-g2012', '-s', 'tb_'+name, '-o', work/name, RTL, ROOT/f'tb_{name}.sv']
    if ref:
        args.extend(['-DPARRETTO', '-I', work])
        if name == 'codec':
            args.extend([ref/'tx/prt_dptx_8b10b_enc.sv', ref/'rx/prt_dprx_8b10b_dec.sv'])
        if name == 'whiten':
            extract(ref/'tx/prt_dptx_scrm.sv', ['calc_lfsr'], work/'ref_whiten.vh')
        if name == 'sdp':
            extract(ref/'tx/prt_dptx_sdp.sv', ['gf_mul_g0','gf_mul_g1','rs_step'], work/'ref_sdp.vh')
    run(args, cwd=work)
    for skew, half in ([(0,13000),(2179,13468),(9181,14555)] if name=='link' else [(0,0)]):
        run(['vvp', work/name, f'+skew={skew}', f'+half={half}'], cwd=work, simulation=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--upstream', type=Path, help='User-supplied Parretto DisplayPort checkout')
    parser.add_argument('--hd', action='store_true', help='Run two 720p frames with Verilator and C++20')
    parser.add_argument('--synth', action='store_true', help='Additional generic Yosys checks')
    args = parser.parse_args()
    OUT.mkdir(exist_ok=True, parents=True)
    if (ROOT/'codec.cv').read_text() != generate():
        raise SystemExit('Stale codec.cv')
    run(['cargo','build','--locked','--offline','--release'],cwd=ROOT.parent)
    sources = sorted(ROOT.glob('*.cv'))
    run([CV,'-B',*sources,'-o',RTL,'--manifest',OUT/'design.json'],log='warnings.log')
    for top, periods in [('dp_720p', (20,26.936064,6.172848)), ('dp_sink',(None,26,6.172848)),
                         ('dp_dpcd',(20,None,6.172848)), ('dp_policy',(20,None,None))]:
        clocks = [s for clk,v in zip(('pclk','vclk','link'),periods) if v for s in ('-p',f'{clk}={v}')]
        run([CV,'-B',*sources,'--top',top,'--emit','sdc',*clocks,'-o',OUT/(top+'.sdc')])
    run([CV,'-B',*sources,'--top','dp_demo','--emit','sdc','-p','pclk=20',
         '-p','tx_clk=26.936064','-p','rx_clk=26','-p','link=6.172848','-o',OUT/'dp_demo.sdc'])
    run(['iverilog','-g2005','-tnull',RTL])
    print('PASS build, Verilog-2001, SDC templates. Inspect', OUT/'warnings.log', flush=True)
    with tempfile.TemporaryDirectory() as tmp:
        for name in ('codec','whiten','align','sdp','axis','policy','link'):
            simulate(name,Path(tmp))
        if args.upstream:
            ref = args.upstream.resolve()/'gateware/src'
            print('Comparing with', ref, flush=True)
            for name in ('codec','whiten','sdp'):
                simulate(name,Path(tmp),ref)
    if args.hd:
        run(['verilator','--binary','-CFLAGS','-std=c++20','-j','2','--timing',
             '-Wno-TIMESCALEMOD','--top-module','tb_hd','--Mdir',OUT/'hd',RTL,ROOT/'tb_hd.sv'],
            log='verilator.log')
        run([OUT/'hd/Vtb_hd'],simulation=True)
    if args.synth:
        for top in ('dp_demo','dp_axis_rx','dp_axis_tx','dp_720p','dp_sink','dp_policy','dp_dpcd','dp_align','dp_sdp_parity','dp_bars','dp_compact'):
            run(['yosys','-p', f'read_verilog displayport.v; hierarchy -check -top {top}; synth -top {top}; check -assert; stat'],log=top+'.log')
            print('PASS generic synthesis',top,flush=True)


if __name__ == '__main__':
    main()
