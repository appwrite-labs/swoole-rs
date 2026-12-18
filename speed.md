# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `b33bc7b` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,956 | 15,751 | 0.8860× | 0.89× | ✅ |
| echo-1k | 17,052 | 18,701 | 0.9118× | 0.91× | ✅ |
| json | 22,208 | 23,609 | 0.9407× | 0.95× | ✅ |
| service-health | 16,579 | 18,369 | 0.9025× | 0.91× | ✅ |
| websocket | 7,035 | 8,490 | 0.8286× | 0.82× | ✅ |
| timer | 206,301 | 274,694 | 0.7510× | 0.75185× | ✅ |
| app | 130,156 | 139,532 | 0.9328× | 0.92× | ✅ |
| http2 | 19,304 | 21,463 | 0.8994× | 0.92× | ✅ |
| table | 222,969 | 245,931 | 0.9066× | 0.91× | ✅ |
| channel | 93,048 | 101,713 | 0.9148× | 0.9× | ✅ |
| task | 32,998 | 33,347 | 0.9895× | 0.98× | ✅ |
| mysql | 50,860 | 51,610 | 0.9855× | 0.97× | ✅ |
| http-client | 34,697 | 37,456 | 0.9263× | 0.9355× | ✅ |
| gzip | 194,708 | 197,580 | 0.9855× | 0.99× | ✅ |
| websocket-deflate | 180,087 | 181,507 | 0.9922× | 0.99× | ✅ |
| tcp-length | 4,844 | 4,967 | 0.9754× | 0.96× | ✅ |
| tcp-eof | 5,212 | 10,409 | 0.5008× | 0.5× | ✅ |
| udp | 7,738 | 8,163 | 0.9479× | 0.95× | ✅ |
| connect | 18,624 | 20,399 | 0.9130× | 0.89714× | ✅ |
| https | 106,819 | 109,084 | 0.9792× | 0.98× | ✅ |
| wss | 102,153 | 105,046 | 0.9725× | 0.97× | ✅ |
| atomic | 51,082 | 51,698 | 0.9881× | 0.98× | ✅ |
| process-mode | 16,013 | 16,793 | 0.9535× | 0.94295× | ✅ |
| http2-concurrent | 363,480 | 426,575 | 0.8521× | 0.85× | ✅ |
| websocket-64k | 84,986 | 159,951 | 0.5313× | 0.54× | ✅ |
| websocket-fragmented | 11,077 | 16,765 | 0.6607× | 0.67314× | ✅ |
| upload | 417,469 | 1,260,389 | 0.3312× | 0.34× | ✅ |
| static | 33,482 | 64,622 | 0.5181× | 0.52× | ✅ |
| client | 19,017 | 20,189 | 0.9419× | 0.93× | ✅ |
| socket | 20,216 | 21,497 | 0.9404× | 0.93× | ✅ |
| pgsql | 23,391 | 26,650 | 0.8777× | 0.92× | ✅ |
| sqlite | 23,789 | 25,857 | 0.9200× | 0.92× | ✅ |
| curl | 84,039 | 88,071 | 0.9542× | 0.96× | ✅ |
| dns | 231,631 | 234,148 | 0.9892× | 0.99× | ✅ |
| file | 103,932 | 129,525 | 0.8024× | 0.79× | ✅ |

Geometric mean 0.8451×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
