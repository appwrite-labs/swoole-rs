# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `e385a00` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,952 | 15,751 | 0.8858× | 0.89× | ✅ |
| echo-1k | 17,045 | 18,701 | 0.9115× | 0.91× | ✅ |
| json | 22,204 | 23,618 | 0.9401× | 0.95× | ✅ |
| service-health | 16,572 | 18,372 | 0.9020× | 0.91× | ✅ |
| websocket | 7,031 | 8,490 | 0.8282× | 0.82× | ✅ |
| timer | 204,033 | 274,546 | 0.7432× | 0.75185× | ✅ |
| app | 130,055 | 139,571 | 0.9318× | 0.92× | ✅ |
| http2 | 19,306 | 21,463 | 0.8995× | 0.9× | ✅ |
| table | 222,192 | 245,931 | 0.9035× | 0.91× | ✅ |
| channel | 93,044 | 101,713 | 0.9148× | 0.9× | ✅ |
| task | 32,991 | 33,351 | 0.9892× | 0.98× | ✅ |
| mysql | 50,803 | 51,617 | 0.9842× | 0.97× | ✅ |
| http-client | 34,671 | 37,449 | 0.9258× | 0.93× | ✅ |
| gzip | 194,704 | 197,583 | 0.9854× | 0.99× | ✅ |
| websocket-deflate | 180,083 | 181,507 | 0.9922× | 0.99× | ✅ |
| tcp-length | 4,840 | 4,967 | 0.9745× | 0.96× | ✅ |
| tcp-eof | 5,208 | 10,410 | 0.5003× | 0.5× | ✅ |
| udp | 7,734 | 8,163 | 0.9474× | 0.95× | ✅ |
| connect | 18,612 | 20,399 | 0.9124× | 0.89714× | ✅ |
| https | 106,810 | 109,084 | 0.9792× | 0.98× | ✅ |
| wss | 102,150 | 105,050 | 0.9724× | 0.97× | ✅ |
| atomic | 51,087 | 51,698 | 0.9882× | 0.98× | ✅ |
| process-mode | 16,002 | 16,802 | 0.9524× | 0.94295× | ✅ |
| http2-concurrent | 363,555 | 426,767 | 0.8519× | 0.85× | ✅ |
| websocket-64k | 84,984 | 159,951 | 0.5313× | 0.54× | ✅ |
| websocket-fragmented | 11,073 | 16,765 | 0.6605× | 0.67× | ✅ |
| upload | 417,478 | 1,260,398 | 0.3312× | 0.34× | ✅ |
| static | 33,471 | 64,615 | 0.5180× | 0.52× | ✅ |
| client | 18,992 | 20,189 | 0.9407× | 0.93× | ✅ |
| socket | 20,202 | 21,497 | 0.9398× | 0.93× | ✅ |
| pgsql | 23,326 | 26,647 | 0.8754× | 0.88× | ✅ |
| sqlite | 23,771 | 25,857 | 0.9193× | 0.92× | ✅ |
| curl | 84,075 | 87,795 | 0.9576× | 0.96× | ✅ |
| dns | 231,335 | 233,953 | 0.9888× | 0.99× | ✅ |
| file | 103,839 | 129,526 | 0.8017× | 0.79× | ✅ |

Geometric mean 0.8444×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
