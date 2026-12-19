# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `b33bc7b` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,956 | 15,751 | 0.8860× | 0.89× | ✅ |
| echo-1k | 17,052 | 18,701 | 0.9118× | 0.91× | ✅ |
| json | 22,213 | 23,609 | 0.9408× | 0.95× | ✅ |
| service-health | 16,576 | 18,372 | 0.9022× | 0.91× | ✅ |
| websocket | 7,035 | 8,489 | 0.8288× | 0.82× | ✅ |
| timer | 206,284 | 274,519 | 0.7514× | 0.75185× | ✅ |
| app | 130,099 | 139,524 | 0.9325× | 0.92× | ✅ |
| http2 | 19,299 | 21,459 | 0.8993× | 0.92× | ✅ |
| table | 222,969 | 245,934 | 0.9066× | 0.91× | ✅ |
| channel | 93,048 | 101,713 | 0.9148× | 0.9× | ✅ |
| task | 32,998 | 33,356 | 0.9893× | 0.98× | ✅ |
| mysql | 50,860 | 51,604 | 0.9856× | 0.97× | ✅ |
| http-client | 34,705 | 37,453 | 0.9266× | 0.9355× | ✅ |
| gzip | 194,708 | 197,580 | 0.9855× | 0.99× | ✅ |
| websocket-deflate | 180,083 | 181,504 | 0.9922× | 0.99× | ✅ |
| tcp-length | 4,844 | 4,968 | 0.9752× | 0.96× | ✅ |
| tcp-eof | 5,212 | 10,410 | 0.5007× | 0.5× | ✅ |
| udp | 7,737 | 8,163 | 0.9479× | 0.95× | ✅ |
| connect | 18,624 | 20,399 | 0.9130× | 0.89714× | ✅ |
| https | 106,819 | 109,076 | 0.9793× | 0.98× | ✅ |
| wss | 102,158 | 105,050 | 0.9725× | 0.97× | ✅ |
| atomic | 51,082 | 51,698 | 0.9881× | 0.98× | ✅ |
| process-mode | 16,013 | 16,806 | 0.9528× | 0.94295× | ✅ |
| http2-concurrent | 362,713 | 426,768 | 0.8499× | 0.85× | ✅ |
| websocket-64k | 84,991 | 159,955 | 0.5313× | 0.54× | ✅ |
| websocket-fragmented | 11,077 | 16,768 | 0.6606× | 0.67314× | ✅ |
| upload | 417,459 | 1,260,398 | 0.3312× | 0.34× | ✅ |
| static | 33,566 | 64,698 | 0.5188× | 0.52× | ✅ |
| client | 19,017 | 20,190 | 0.9419× | 0.93× | ✅ |
| socket | 20,222 | 21,493 | 0.9409× | 0.93× | ✅ |
| pgsql | 23,379 | 26,653 | 0.8772× | 0.92× | ✅ |
| sqlite | 23,785 | 25,857 | 0.9199× | 0.92× | ✅ |
| curl | 84,394 | 87,796 | 0.9613× | 0.96× | ✅ |
| dns | 231,555 | 233,787 | 0.9905× | 0.99× | ✅ |
| file | 103,939 | 129,526 | 0.8025× | 0.79× | ✅ |

Geometric mean 0.8453×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
