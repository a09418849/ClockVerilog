"""Optional pin-load experiment for the flattened dp_demo design.

Run with a user-supplied Nangate45 typical Liberty file. Only the buffer
interface is read. All other logic remains generic.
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
    regs, buffers = set(), set()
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
        if cell['type'] == 'BUF_X1':
            buffers.update(cell['connections']['Z'])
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

    return dict(sync_final=summary(final), other_dff=summary(regs-final), buffers=summary(buffers))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('liberty', type=Path)
    args = parser.parse_args()
    OUT.mkdir(exist_ok=True, parents=True)
    run(['cargo', 'build', '--locked', '--offline', '--release'], cwd=ROOT.parent)
    stats = {}
    with tempfile.TemporaryDirectory() as work:
        work = Path(work)
        (work / 'cells.lib').symlink_to(args.liberty.resolve(strict=True))
        for label in ('portable', 'retained'):
            opts = ['--buffer-cell', 'BUF_X1'] if label == 'retained' else []
            prefix = 'read_liberty -lib cells.lib; ' if opts else ''
            run([CV, *sorted(ROOT.glob('*.cv')), '-B', *opts, '-o', 'design.v'], cwd=work)
            run(['yosys', '-p', prefix + 'read_verilog design.v; synth -top dp_demo -flatten; '
                 'check -assert; write_json flat.json'], cwd=work)
            stats[label] = analyze(work / 'flat.json')
            if opts and not stats[label]['buffers']:
                raise ValueError('The selected library did not preserve BUF_X1')
    report = json.dumps(stats, indent=2)
    (OUT / 'pin_counts.txt').write_text(report + '\n')
    print(report)


if __name__ == '__main__':
    main()
