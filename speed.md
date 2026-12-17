# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `b33bc7b` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,951 | 15,751 | 0.8858× | 0.89× | ✅ |
| echo-1k | 17,047 | 18,701 | 0.9116× | 0.91× | ✅ |
| json | 22,208 | 23,609 | 0.9407× | 0.95× | ✅ |
| service-health | 16,576 | 18,372 | 0.9022× | 0.91× | ✅ |
| websocket | 7,035 | 8,490 | 0.8287× | 0.82× | ✅ |
| timer | 206,317 | 274,633 | 0.7512× | 0.75185× | ✅ |
| app | 130,147 | 139,600 | 0.9323× | 0.92× | ✅ |
| http2 | 19,300 | 21,459 | 0.8994× | 0.92× | ✅ |
| table | 222,969 | 245,931 | 0.9066× | 0.91× | ✅ |
| channel | 93,048 | 101,713 | 0.9148× | 0.9× | ✅ |
| task | 32,999 | 33,347 | 0.9896× | 0.98× | ✅ |
| mysql | 50,854 | 51,613 | 0.9853× | 0.97× | ✅ |
| http-client | 34,698 | 37,450 | 0.9265× | 0.9355× | ✅ |
| gzip | 194,708 | 197,580 | 0.9855× | 0.99× | ✅ |
| websocket-deflate | 180,083 | 181,504 | 0.9922× | 0.99× | ✅ |
| tcp-length | 4,844 | 4,967 | 0.9754× | 0.96× | ✅ |
| tcp-eof | 5,212 | 10,410 | 0.5007× | 0.5× | ✅ |
| udp | 7,737 | 8,163 | 0.9479× | 0.95× | ✅ |
| connect | 18,620 | 20,399 | 0.9128× | 0.89714× | ✅ |
| https | 106,825 | 109,080 | 0.9793× | 0.98× | ✅ |
| wss | 102,158 | 105,050 | 0.9725× | 0.97× | ✅ |
| atomic | 51,082 | 51,698 | 0.9881× | 0.98× | ✅ |
| process-mode | 16,018 | 16,798 | 0.9536× | 0.94295× | ✅ |
| http2-concurrent | 362,696 | 426,768 | 0.8499× | 0.85× | ✅ |
| websocket-64k | 84,991 | 159,955 | 0.5313× | 0.54× | ✅ |
| websocket-fragmented | 11,077 | 16,768 | 0.6606× | 0.67314× | ✅ |
| upload | 417,459 | 1,260,398 | 0.3312× | 0.34× | ✅ |
| static | 33,290 | 64,422 | 0.5167× | 0.52× | ✅ |
| client | 19,016 | 20,189 | 0.9419× | 0.93× | ✅ |
| socket | 20,222 | 21,497 | 0.9407× | 0.93× | ✅ |
| pgsql | 23,382 | 26,642 | 0.8776× | 0.92× | ✅ |
| sqlite | 23,780 | 25,848 | 0.9200× | 0.92× | ✅ |
| curl | 84,264 | 87,780 | 0.9600× | 0.96× | ✅ |
| dns | 231,589 | 233,932 | 0.9900× | 0.99× | ✅ |
| file | 103,921 | 129,519 | 0.8024× | 0.79× | ✅ |

Geometric mean 0.8451×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
