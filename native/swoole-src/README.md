# native/swoole-src

The remaining swoole-src files use their upstream paths.

- `php_swoole.h` comes from v6.3.0 (e0d6065).
- `php_swoole_library.h` comes from v6.3.0 with the cURL callback upload behavior backported from v6.3.1 (16a1cec6). The handler keeps the v6.3.0 declarations for reflection. The C loader is compiled by `native/phphelpers/host.c`.
- `thirdparty/LICENSE`: the PHP License 3.01, for what `native/hooks` keeps of PHP's
  `proc_open`, plain-files wrapper and PDO drivers.
- `thirdparty/LICENSE-ZEND`: the Zend License 2.00, copied verbatim from
  [PHP 8.4.0's Zend license](https://github.com/php/php-src/blob/php-8.4.0/Zend/LICENSE),
  for `native/hooks/zend_execute_private.h`, the part of Swoole's
  `thirdparty/php/zend/zend_execute.c` that `crates/phpstdext` still calls.
