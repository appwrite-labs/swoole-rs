# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `e385a00` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,951 | 15,751 | 0.8857× | 0.89× | ✅ |
| echo-1k | 17,045 | 18,701 | 0.9115× | 0.91× | ✅ |
| json | 22,218 | 23,609 | 0.9410× | 0.95× | ✅ |
| service-health | 16,584 | 18,372 | 0.9026× | 0.91× | ✅ |
| websocket | 7,035 | 8,487 | 0.8290× | 0.82× | ✅ |
| timer | 204,212 | 274,826 | 0.7431× | 0.75× | ✅ |
| app | 130,138 | 139,547 | 0.9326× | 0.92× | ✅ |
| http2 | 19,303 | 21,464 | 0.8993× | 0.9× | ✅ |
| table | 221,694 | 245,934 | 0.9014× | 0.91× | ✅ |
| channel | 93,053 | 101,709 | 0.9149× | 0.9× | ✅ |
| task | 32,986 | 33,351 | 0.9891× | 0.98× | ✅ |
| mysql | 50,800 | 51,617 | 0.9842× | 0.97× | ✅ |
| http-client | 34,675 | 37,448 | 0.9259× | 0.93× | ✅ |
| gzip | 194,704 | 197,580 | 0.9854× | 0.99× | ✅ |
| websocket-deflate | 180,079 | 181,504 | 0.9922× | 0.99× | ✅ |
| tcp-length | 4,840 | 4,967 | 0.9746× | 0.96× | ✅ |
| tcp-eof | 5,208 | 10,410 | 0.5003× | 0.5× | ✅ |
| udp | 7,734 | 8,163 | 0.9474× | 0.95× | ✅ |
| connect | 18,616 | 20,399 | 0.9126× | 0.89714× | ✅ |
| https | 106,806 | 109,076 | 0.9792× | 0.98× | ✅ |
| wss | 102,150 | 105,046 | 0.9724× | 0.97× | ✅ |
| atomic | 51,087 | 51,698 | 0.9882× | 0.98× | ✅ |
| process-mode | 16,003 | 16,802 | 0.9524× | 0.94295× | ✅ |
| http2-concurrent | 363,145 | 426,767 | 0.8509× | 0.85× | ✅ |
| websocket-64k | 84,983 | 159,955 | 0.5313× | 0.54× | ✅ |
| websocket-fragmented | 11,077 | 16,765 | 0.6607× | 0.67× | ✅ |
| upload | 417,477 | 1,260,399 | 0.3312× | 0.34× | ✅ |
| static | 33,478 | 64,622 | 0.5181× | 0.52× | ✅ |
| client | 18,997 | 20,189 | 0.9409× | 0.93× | ✅ |
| socket | 20,202 | 21,497 | 0.9398× | 0.93× | ✅ |
| pgsql | 23,316 | 26,653 | 0.8748× | 0.88× | ✅ |
| sqlite | 23,771 | 25,857 | 0.9193× | 0.92× | ✅ |
| curl | 84,256 | 87,722 | 0.9605× | 0.96× | ✅ |
| dns | 231,352 | 233,956 | 0.9889× | 0.99× | ✅ |
| file | 103,840 | 129,526 | 0.8017× | 0.79× | ✅ |

Geometric mean 0.8445×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
