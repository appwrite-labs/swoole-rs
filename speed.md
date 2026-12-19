# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `b33bc7b` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,956 | 15,747 | 0.8862× | 0.89× | ✅ |
| echo-1k | 17,052 | 18,697 | 0.9120× | 0.91× | ✅ |
| json | 22,212 | 23,615 | 0.9406× | 0.95× | ✅ |
| service-health | 16,578 | 18,372 | 0.9024× | 0.91× | ✅ |
| websocket | 7,040 | 8,485 | 0.8297× | 0.82× | ✅ |
| timer | 206,308 | 274,509 | 0.7516× | 0.75185× | ✅ |
| app | 130,179 | 139,516 | 0.9331× | 0.92× | ✅ |
| http2 | 19,301 | 21,464 | 0.8992× | 0.92× | ✅ |
| table | 223,481 | 245,931 | 0.9087× | 0.91× | ✅ |
| channel | 93,048 | 101,709 | 0.9148× | 0.9× | ✅ |
| task | 32,999 | 33,347 | 0.9896× | 0.98× | ✅ |
| mysql | 50,856 | 51,599 | 0.9856× | 0.97× | ✅ |
| http-client | 34,706 | 37,455 | 0.9266× | 0.9355× | ✅ |
| gzip | 194,712 | 197,583 | 0.9855× | 0.99× | ✅ |
| websocket-deflate | 180,087 | 181,507 | 0.9922× | 0.99× | ✅ |
| tcp-length | 4,844 | 4,967 | 0.9754× | 0.96× | ✅ |
| tcp-eof | 5,212 | 10,409 | 0.5008× | 0.5× | ✅ |
| udp | 7,737 | 8,163 | 0.9478× | 0.95× | ✅ |
| connect | 18,624 | 20,399 | 0.9130× | 0.89714× | ✅ |
| https | 106,819 | 109,076 | 0.9793× | 0.98× | ✅ |
| wss | 102,158 | 105,050 | 0.9725× | 0.97× | ✅ |
| atomic | 51,082 | 51,695 | 0.9881× | 0.98× | ✅ |
| process-mode | 16,017 | 16,793 | 0.9538× | 0.94295× | ✅ |
| http2-concurrent | 362,958 | 426,571 | 0.8509× | 0.85× | ✅ |
| websocket-64k | 84,990 | 159,951 | 0.5314× | 0.54× | ✅ |
| websocket-fragmented | 11,077 | 16,768 | 0.6606× | 0.67314× | ✅ |
| upload | 417,469 | 1,260,389 | 0.3312× | 0.34× | ✅ |
| static | 33,482 | 64,622 | 0.5181× | 0.52× | ✅ |
| client | 19,019 | 20,189 | 0.9420× | 0.93× | ✅ |
| socket | 20,217 | 21,497 | 0.9405× | 0.93× | ✅ |
| pgsql | 23,391 | 26,651 | 0.8777× | 0.92× | ✅ |
| sqlite | 23,787 | 25,857 | 0.9200× | 0.92× | ✅ |
| curl | 84,425 | 87,721 | 0.9624× | 0.96× | ✅ |
| dns | 231,596 | 233,953 | 0.9899× | 0.99× | ✅ |
| file | 103,934 | 129,526 | 0.8024× | 0.79× | ✅ |

Geometric mean 0.8454×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
