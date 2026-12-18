# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `b33bc7b` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,951 | 15,751 | 0.8857× | 0.89× | ✅ |
| echo-1k | 17,052 | 18,701 | 0.9118× | 0.91× | ✅ |
| json | 22,213 | 23,618 | 0.9405× | 0.95× | ✅ |
| service-health | 16,578 | 18,372 | 0.9024× | 0.91× | ✅ |
| websocket | 7,039 | 8,485 | 0.8296× | 0.82× | ✅ |
| timer | 206,304 | 274,535 | 0.7515× | 0.75185× | ✅ |
| app | 130,146 | 139,552 | 0.9326× | 0.92× | ✅ |
| http2 | 19,301 | 21,459 | 0.8994× | 0.92× | ✅ |
| table | 223,481 | 245,931 | 0.9087× | 0.91× | ✅ |
| channel | 93,048 | 101,709 | 0.9148× | 0.9× | ✅ |
| task | 32,994 | 33,350 | 0.9893× | 0.98× | ✅ |
| mysql | 50,860 | 51,613 | 0.9854× | 0.97× | ✅ |
| http-client | 34,702 | 37,449 | 0.9267× | 0.9355× | ✅ |
| gzip | 194,708 | 197,584 | 0.9854× | 0.99× | ✅ |
| websocket-deflate | 180,087 | 181,504 | 0.9922× | 0.99× | ✅ |
| tcp-length | 4,844 | 4,967 | 0.9754× | 0.96× | ✅ |
| tcp-eof | 5,212 | 10,409 | 0.5008× | 0.5× | ✅ |
| udp | 7,737 | 8,163 | 0.9479× | 0.95× | ✅ |
| connect | 18,624 | 20,395 | 0.9132× | 0.89714× | ✅ |
| https | 106,823 | 109,084 | 0.9793× | 0.98× | ✅ |
| wss | 102,153 | 105,050 | 0.9724× | 0.97× | ✅ |
| atomic | 51,077 | 51,698 | 0.9880× | 0.98× | ✅ |
| process-mode | 16,012 | 16,802 | 0.9530× | 0.94295× | ✅ |
| http2-concurrent | 363,274 | 426,767 | 0.8512× | 0.85× | ✅ |
| websocket-64k | 84,986 | 159,952 | 0.5313× | 0.54× | ✅ |
| websocket-fragmented | 11,077 | 16,765 | 0.6607× | 0.67314× | ✅ |
| upload | 417,473 | 1,260,398 | 0.3312× | 0.34× | ✅ |
| static | 33,490 | 64,622 | 0.5182× | 0.52× | ✅ |
| client | 19,017 | 20,189 | 0.9419× | 0.93× | ✅ |
| socket | 20,222 | 21,497 | 0.9407× | 0.93× | ✅ |
| pgsql | 23,381 | 26,642 | 0.8776× | 0.92× | ✅ |
| sqlite | 23,780 | 25,848 | 0.9200× | 0.92× | ✅ |
| curl | 84,278 | 87,642 | 0.9616× | 0.96× | ✅ |
| dns | 231,251 | 233,815 | 0.9890× | 0.99× | ✅ |
| file | 103,929 | 129,515 | 0.8024× | 0.79× | ✅ |

Geometric mean 0.8453×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
