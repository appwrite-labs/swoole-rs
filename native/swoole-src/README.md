# native/swoole-src

The remaining swoole-src files use their upstream paths.

- `php_swoole.h` comes from v6.3.0 (e0d6065).
- `php_swoole_library.h` embeds the PHP sources from v6.3.1 (16a1cec6), including the cURL upload handler. Its C loader comes from v6.3.0 and is compiled by `native/phphelpers/host.c`.
- `thirdparty/LICENSE`: the PHP License 3.01, for what `native/hooks` keeps of PHP's
  `proc_open`, plain-files wrapper and PDO drivers.
- `thirdparty/LICENSE-ZEND`: the Zend License 2.00, copied verbatim from
  [PHP 8.4.0's Zend license](https://github.com/php/php-src/blob/php-8.4.0/Zend/LICENSE),
  for `native/hooks/zend_execute_private.h`, the part of Swoole's
  `thirdparty/php/zend/zend_execute.c` that `crates/phpstdext` still calls.
