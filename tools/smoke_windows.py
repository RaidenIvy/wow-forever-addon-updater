"""Exercise the distributed executable without a system Python in its environment."""
import argparse
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('exe', type=Path)
    exe = parser.parse_args().exe.resolve(strict=True)
    with tempfile.TemporaryDirectory(prefix='wow-release-test-') as tmp:
        base = Path(tmp)
        local = base / 'Profil de test'
        local.mkdir()
        game = base / 'Jeux de test' / 'World of Warcraft'
        addons = game / '_forever_' / 'Interface' / 'AddOns'
        addons.mkdir(parents=True)
        (game / '.build.info').write_text('Product!STRING:0|Active!DEC:1|Version!STRING:0\nwowf|1|1.60.1.1\n')
        pref = local / 'WoWForeverAddonUpdater'
        pref.mkdir()
        (pref / 'installation.txt').write_text(str(addons), encoding='utf-8')
        portable = base / 'Téléchargement de test' / exe.name
        portable.parent.mkdir()
        shutil.copyfile(exe, portable)
        env = os.environ.copy()
        env.update(PATH=str(Path(os.environ['SystemRoot'])/'System32'), LOCALAPPDATA=str(local),
                   PYTHONHOME=str(base/'python-absent'), PYTHONPATH=str(base/'modules-absents'),
                   WOW_FOREVER_ADDONS=str(addons), WOW_FOREVER_LANG='fr', PYTHONNOUSERSITE='1')
        for k in ('VIRTUAL_ENV', 'CONDA_PREFIX', 'WAGO_API_TOKEN'):
            env.pop(k, None)
        assert not shutil.which('python.exe', path=env['PATH'])
        for args, expected in ((['--version'], '2.0.2'), (['--help'], '--check'),
                               ([], 'Aucune mise à jour nécessaire.'), (['--check'], 'Vérification seule.'),
                               (['--lang', 'en', '--check'], 'Check only.'),
                               (['--lang=de', '--check'], 'Nur Prüfung.'),
                               (['--lang=es', '--check'], 'Solo comprobación.'),
                               (['--lang', 'en','--help'], 'Choose the display language')):
            run = subprocess.run([str(portable), *args], cwd=base, env=env, input=b'',
                                 capture_output=True, timeout=100)
            output = (run.stdout + run.stderr).decode('utf-8', errors='replace')
            if run.returncode or expected not in output:
                raise RuntimeError(f'{args} failed ({run.returncode})\n{output}')
            if '--check' in args:
                assert '[1/2]' in output and '[2/2]' in output and '[3/' not in output
                assert '\x1b' not in output and '\r' not in output.replace('\r\n','\n')
        preview = subprocess.run([str(portable), '--recovery-status', '--addons-dir', str(addons)],
                                 cwd=base, env=env, input=b'', capture_output=True, timeout=20, check=True)
        assert json.loads(preview.stdout) == {'status': 'clean', 'addons': []}
        assert not (game / '_forever_' / '.mise-a-jour-addons').exists()
        assert not list(addons.iterdir())
        assert list(portable.parent.iterdir()) == [portable]
    print('OK: standalone startup, version, help, no-argument launch and read-only check.')


if __name__ == '__main__':
    main()
