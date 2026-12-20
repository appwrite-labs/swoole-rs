# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `b33bc7b` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,956 | 15,751 | 0.8860× | 0.89× | ✅ |
| echo-1k | 17,052 | 18,701 | 0.9118× | 0.91× | ✅ |
| json | 22,208 | 23,610 | 0.9406× | 0.95× | ✅ |
| service-health | 16,576 | 18,372 | 0.9022× | 0.91× | ✅ |
| websocket | 7,035 | 8,489 | 0.8287× | 0.82× | ✅ |
| timer | 206,285 | 274,523 | 0.7514× | 0.75185× | ✅ |
| app | 130,126 | 139,546 | 0.9325× | 0.92× | ✅ |
| http2 | 19,296 | 21,462 | 0.8991× | 0.92× | ✅ |
| table | 222,964 | 245,931 | 0.9066× | 0.91× | ✅ |
| channel | 93,048 | 101,709 | 0.9148× | 0.9× | ✅ |
| task | 32,999 | 33,360 | 0.9892× | 0.98× | ✅ |
| mysql | 50,856 | 51,608 | 0.9854× | 0.97× | ✅ |
| http-client | 34,705 | 37,448 | 0.9267× | 0.9355× | ✅ |
| gzip | 194,708 | 197,580 | 0.9855× | 0.99× | ✅ |
| websocket-deflate | 180,083 | 181,504 | 0.9922× | 0.99× | ✅ |
| tcp-length | 4,844 | 4,968 | 0.9752× | 0.96× | ✅ |
| tcp-eof | 5,212 | 10,409 | 0.5008× | 0.5× | ✅ |
| udp | 7,737 | 8,163 | 0.9479× | 0.95× | ✅ |
| connect | 18,624 | 20,395 | 0.9132× | 0.89714× | ✅ |
| https | 106,823 | 109,084 | 0.9793× | 0.98× | ✅ |
| wss | 102,153 | 105,050 | 0.9724× | 0.97× | ✅ |
| atomic | 51,077 | 51,698 | 0.9880× | 0.98× | ✅ |
| process-mode | 16,013 | 16,802 | 0.9530× | 0.94295× | ✅ |
| http2-concurrent | 362,788 | 426,768 | 0.8501× | 0.85× | ✅ |
| websocket-64k | 84,986 | 159,955 | 0.5313× | 0.54× | ✅ |
| websocket-fragmented | 11,082 | 16,765 | 0.6610× | 0.67314× | ✅ |
| upload | 417,460 | 1,260,395 | 0.3312× | 0.34× | ✅ |
| static | 33,492 | 64,624 | 0.5183× | 0.52× | ✅ |
| client | 19,016 | 20,189 | 0.9419× | 0.93× | ✅ |
| socket | 20,217 | 21,493 | 0.9406× | 0.93× | ✅ |
| pgsql | 23,373 | 26,654 | 0.8769× | 0.92× | ✅ |
| sqlite | 23,787 | 25,857 | 0.9199× | 0.92× | ✅ |
| curl | 84,334 | 87,721 | 0.9614× | 0.96× | ✅ |
| dns | 231,191 | 233,962 | 0.9882× | 0.99× | ✅ |
| file | 103,939 | 129,531 | 0.8024× | 0.79× | ✅ |

Geometric mean 0.8452×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
