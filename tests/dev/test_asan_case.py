"""Sanitizer comparisons retain libc's locales and detect invalid reads."""
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest

from tools.asan import ROOT, compilers, origin


PROBE = r'''
#include <locale.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <strings.h>

int main(int argc, char **argv) {
    if (argc > 1) {
        char *short_string = (char *)malloc(1);
        short_string[0] = 'a';
        return argv[1][0] == 'n' ? strncasecmp(short_string, "aa", 2)
                                 : strcasecmp(short_string, "aa");
    }
    const char *locales[] = {"C", "C.UTF-8", "en_US.ISO8859-1",
                             "tr_TR.ISO8859-9", "tr_TR.UTF-8"};
    for (const char **locale = locales; locale != locales + 5; ++locale) {
        if (!setlocale(LC_ALL, *locale)) return 2;
        uint64_t hash = 0;
        for (unsigned a = 0; a < 256; ++a) {
            for (unsigned b = 0; b < 256; ++b) {
                char left[] = {(char)a, 'a', 0, 'B'};
                char right[] = {(char)b, 'A', 0, 'c'};
                for (size_t length = 0; length <= 4; ++length) {
                    int result = strncasecmp(left, right, length);
                    hash = hash * 31 + (result > 0) - (result < 0);
                }
                int result = strcasecmp(left, right);
                hash = hash * 31 + (result > 0) - (result < 0);
            }
        }
        printf("%s %llu\n", *locale, (unsigned long long)hash);
    }
}
'''


@unittest.skipUnless(sys.platform == 'linux' and shutil.which('clang'),
                     'requires the Linux sanitizer toolchain and gate locales')
class CaseComparisons(unittest.TestCase):
    def test_libc_equivalence_and_memory_checks(self):
        (ROOT / 'target').mkdir(exist_ok=True)
        with tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='asan-case-') as directory:
            out = Path(directory)
            source = out / 'probe.c'
            source.write_text(PROBE)
            plain = out / 'plain'
            subprocess.run(['clang', '-fno-builtin', source, '-o', plain], check=True,
                           capture_output=True)
            expected = subprocess.check_output([plain], text=True)
            env = compilers(out / 'bin')
            env.update(ASAN_OPTIONS='', UBSAN_OPTIONS='', LSAN_OPTIONS='')
            for compiler in ['CC', 'CXX']:
                with self.subTest(compiler=compiler):
                    obj, binary = out / 'probe.o', out / 'probe'
                    subprocess.run([env[compiler], '-fno-builtin', '-c', source, '-o', obj],
                                   env=env, check=True, capture_output=True)
                    subprocess.run([env[compiler], obj, '-o', binary], env=env,
                                   check=True, capture_output=True)
                    self.assertEqual(subprocess.check_output([binary], env=env, text=True), expected)
                    # Libtool records the helper in its compiler dependencies and passes it back.
                    subprocess.run([env[compiler], obj, Path(env['CC']).parent / 'case.o', '-o', binary],
                                   env=env, check=True, capture_output=True)
                    self.assertEqual(subprocess.check_output([binary], env=env, text=True), expected)
                    for comparison in ['n', 'unbounded']:
                        failed = subprocess.run([binary, comparison], env=env, text=True,
                                                capture_output=True)
                        self.assertNotEqual(failed.returncode, 0)
                        self.assertIn('AddressSanitizer: heap-buffer-overflow', failed.stderr)

    def test_c_executable_loads_cxx_that_throws(self):
        """PHP is C and dlopens swoole.so, whose C++ throws."""
        (ROOT / 'target').mkdir(exist_ok=True)
        with tempfile.TemporaryDirectory(dir=ROOT / 'target', prefix='asan-throw-') as directory:
            out = Path(directory)
            (out / 'thrower.cc').write_text(
                'extern "C" int thrower() { try { throw 7; } catch (int value) { return value; } }\n')
            (out / 'loader.c').write_text('''
#include <dlfcn.h>
int main(int argc, char **argv) {
    void *library = dlopen(argv[1], RTLD_NOW);
    int (*thrower)(void) = library ? (int (*)(void))dlsym(library, "thrower") : 0;
    return thrower ? thrower() : 1;
}
''')
            env = compilers(out / 'bin')
            env.update(ASAN_OPTIONS='', UBSAN_OPTIONS='', LSAN_OPTIONS='')
            subprocess.run([env['CXX'], '-fPIC', '-shared', out / 'thrower.cc', '-o', out / 'thrower.so'],
                           env=env, check=True, capture_output=True)
            subprocess.run([env['CC'], out / 'loader.c', '-o', out / 'loader'], env=env, check=True,
                           capture_output=True)
            result = subprocess.run([out / 'loader', out / 'thrower.so'], env=env, text=True,
                                    capture_output=True)
            self.assertEqual((result.returncode, result.stderr), (7, ''))


class Origin(unittest.TestCase):
    def test_module_map_gives_a_frameless_report_its_origin(self):
        """print_module_map=1: the stack names only PHP, the map names the engine."""
        report = (f'==1==ERROR: AddressSanitizer: allocation-size-too-big\n'
                  f'    #0 0x1 in malloc ({ROOT}/target/asan/php/bin/php+0x1)\n'
                  f'==1==Process memory map follows:\n'
                  f'\t0x1-0x2\t{ROOT}/target/asan/php/bin/php\n'
                  f'\t0x3-0x4\t{ROOT}/%s\n'
                  f'==1==End of process memory map.\n')
        self.assertEqual(origin(report % 'target/upstream/src/modules/swoole.so'), 'upstream')
        self.assertEqual(origin(report % 'target/ext/swoole.so'), 'ours')


if __name__ == '__main__':
    unittest.main()
