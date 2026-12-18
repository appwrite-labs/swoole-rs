# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `b33bc7b` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,951 | 15,751 | 0.8857× | 0.89× | ✅ |
| echo-1k | 17,047 | 18,701 | 0.9116× | 0.91× | ✅ |
| json | 22,208 | 23,609 | 0.9407× | 0.95× | ✅ |
| service-health | 16,576 | 18,372 | 0.9022× | 0.91× | ✅ |
| websocket | 7,035 | 8,485 | 0.8291× | 0.82× | ✅ |
| timer | 206,251 | 274,517 | 0.7513× | 0.75185× | ✅ |
| app | 130,158 | 139,522 | 0.9329× | 0.92× | ✅ |
| http2 | 19,302 | 21,463 | 0.8993× | 0.92× | ✅ |
| table | 222,969 | 245,931 | 0.9066× | 0.91× | ✅ |
| channel | 93,048 | 101,709 | 0.9148× | 0.9× | ✅ |
| task | 32,999 | 33,351 | 0.9895× | 0.98× | ✅ |
| mysql | 50,854 | 51,617 | 0.9852× | 0.97× | ✅ |
| http-client | 34,698 | 37,449 | 0.9265× | 0.9355× | ✅ |
| gzip | 194,712 | 197,583 | 0.9855× | 0.99× | ✅ |
| websocket-deflate | 180,087 | 181,507 | 0.9922× | 0.99× | ✅ |
| tcp-length | 4,844 | 4,967 | 0.9754× | 0.96× | ✅ |
| tcp-eof | 5,212 | 10,410 | 0.5007× | 0.5× | ✅ |
| udp | 7,737 | 8,163 | 0.9479× | 0.95× | ✅ |
| connect | 18,624 | 20,399 | 0.9130× | 0.89714× | ✅ |
| https | 106,823 | 109,084 | 0.9793× | 0.98× | ✅ |
| wss | 102,153 | 105,049 | 0.9724× | 0.97× | ✅ |
| atomic | 51,082 | 51,698 | 0.9881× | 0.98× | ✅ |
| process-mode | 16,013 | 16,806 | 0.9528× | 0.94295× | ✅ |
| http2-concurrent | 362,634 | 426,763 | 0.8497× | 0.85× | ✅ |
| websocket-64k | 84,992 | 159,951 | 0.5314× | 0.54× | ✅ |
| websocket-fragmented | 11,077 | 16,768 | 0.6606× | 0.67314× | ✅ |
| upload | 417,455 | 1,260,398 | 0.3312× | 0.34× | ✅ |
| static | 33,493 | 64,651 | 0.5180× | 0.52× | ✅ |
| client | 19,017 | 20,189 | 0.9419× | 0.93× | ✅ |
| socket | 20,221 | 21,497 | 0.9407× | 0.93× | ✅ |
| pgsql | 23,390 | 26,651 | 0.8776× | 0.92× | ✅ |
| sqlite | 23,789 | 25,857 | 0.9200× | 0.92× | ✅ |
| curl | 84,242 | 87,657 | 0.9610× | 0.96× | ✅ |
| dns | 230,923 | 234,160 | 0.9862× | 0.99× | ✅ |
| file | 103,932 | 129,524 | 0.8024× | 0.79× | ✅ |

Geometric mean 0.8451×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
