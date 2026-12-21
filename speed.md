# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `ea370b1` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,951 | 15,751 | 0.8857× | 0.89× | ✅ |
| echo-1k | 17,052 | 18,701 | 0.9118× | 0.91× | ✅ |
| json | 22,208 | 23,609 | 0.9407× | 0.95× | ✅ |
| service-health | 16,580 | 18,372 | 0.9025× | 0.91× | ✅ |
| websocket | 7,035 | 8,489 | 0.8287× | 0.82× | ✅ |
| timer | 206,459 | 274,718 | 0.7515× | 0.75185× | ✅ |
| app | 130,135 | 139,586 | 0.9323× | 0.92× | ✅ |
| http2 | 19,298 | 21,459 | 0.8993× | 0.92× | ✅ |
| table | 222,969 | 245,931 | 0.9066× | 0.91× | ✅ |
| channel | 93,048 | 101,709 | 0.9148× | 0.9× | ✅ |
| task | 32,999 | 33,360 | 0.9892× | 0.98× | ✅ |
| mysql | 50,857 | 51,602 | 0.9856× | 0.97× | ✅ |
| http-client | 34,709 | 37,448 | 0.9269× | 0.9355× | ✅ |
| gzip | 194,708 | 197,580 | 0.9855× | 0.99× | ✅ |
| websocket-deflate | 180,083 | 181,504 | 0.9922× | 0.99× | ✅ |
| tcp-length | 4,844 | 4,968 | 0.9752× | 0.96× | ✅ |
| tcp-eof | 5,212 | 10,410 | 0.5007× | 0.5× | ✅ |
| udp | 7,737 | 8,163 | 0.9478× | 0.95× | ✅ |
| connect | 18,620 | 20,399 | 0.9128× | 0.89714× | ✅ |
| https | 106,819 | 109,084 | 0.9792× | 0.98× | ✅ |
| wss | 102,148 | 105,050 | 0.9724× | 0.97× | ✅ |
| atomic | 51,082 | 51,695 | 0.9881× | 0.98× | ✅ |
| process-mode | 16,013 | 16,802 | 0.9530× | 0.94295× | ✅ |
| http2-concurrent | 363,052 | 426,768 | 0.8507× | 0.85× | ✅ |
| websocket-64k | 84,988 | 159,955 | 0.5313× | 0.54× | ✅ |
| websocket-fragmented | 11,082 | 16,765 | 0.6610× | 0.67314× | ✅ |
| upload | 417,467 | 1,260,398 | 0.3312× | 0.34× | ✅ |
| static | 33,490 | 64,634 | 0.5181× | 0.52× | ✅ |
| client | 19,016 | 20,190 | 0.9419× | 0.93× | ✅ |
| socket | 20,217 | 21,496 | 0.9405× | 0.93× | ✅ |
| pgsql | 23,382 | 26,651 | 0.8773× | 0.92× | ✅ |
| sqlite | 23,779 | 25,857 | 0.9196× | 0.92× | ✅ |
| curl | 84,444 | 87,719 | 0.9627× | 0.96× | ✅ |
| dns | 231,118 | 233,872 | 0.9882× | 0.99× | ✅ |
| file | 103,928 | 129,525 | 0.8024× | 0.79× | ✅ |

Geometric mean 0.8452×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
