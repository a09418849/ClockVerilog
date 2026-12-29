"""Optional pin-load experiment for the flattened dp_demo design.

All measurements are external to ClockVerilog.
"""
import argparse
from collections import Counter, defaultdict
import json
from pathlib import Path
import re
import tempfile

from verify import CV, OUT, ROOT, run


def analyze(filename):
    design = json.loads(filename.read_text())['modules']['dp_demo']
    loads = Counter()
    regs = set()
    aliases = defaultdict(list)
    for name, net in design['netnames'].items():
        for i, bit in enumerate(net['bits']):
            if isinstance(bit, int):
                aliases[bit].append(name + (f'[{i}]' if len(net['bits']) > 1 else ''))
    for cell in design['cells'].values():
        for pin, bits in cell['connections'].items():
            if cell['port_directions'][pin] == 'input':
                loads.update(b for b in bits if isinstance(b, int))
        if 'DFF' in cell['type']:
            regs.update(cell['connections']['Q'])
    # The experiment uses three-stage chains. Count merged nets only once.
    final = {b for b in regs if any(re.search(r'_sync_(?:.*_)?3$', n) for n in aliases[b])}
    if not final:
        raise ValueError('No named final synchronizer outputs found')

    def summary(bits):
        if not bits:
            return {}
        worst = max(bits, key=lambda b: (loads[b], b))
        names = sorted(aliases[worst], key=lambda n: ('branch' in n, n.startswith('$'), len(n), n))
        return dict(distinct=len(bits), over32=sum(loads[b] > 32 for b in bits),
                    max_pins=loads[worst], example=names[:3])

    return dict(sync_final=summary(final), other_dff=summary(regs-final))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.parse_args()
    OUT.mkdir(exist_ok=True, parents=True)
    run(['cargo', 'build', '--locked', '--offline', '--release'], cwd=ROOT.parent)
    with tempfile.TemporaryDirectory() as work:
        work = Path(work)
        run([CV, *sorted(ROOT.glob('*.cv')), '-o', 'design.v'], cwd=work)
        run(['yosys', '-p', 'read_verilog design.v; synth -top dp_demo -flatten; '
             'check -assert; write_json flat.json'], cwd=work)
        stats = analyze(work / 'flat.json')
    report = json.dumps(stats, indent=2)
    (OUT / 'pin_counts.txt').write_text(report + '\n')
    print(report)


if __name__ == '__main__':
    main()
