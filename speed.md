# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `fd92f8e` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,935 | 15,741 | 0.8852× | 0.89× | ✅ |
| echo-1k | 17,006 | 18,711 | 0.9088× | 0.91× | ✅ |
| json | 22,265 | 23,652 | 0.9414× | 0.95× | ✅ |
| service-health | 16,558 | 18,353 | 0.9022× | 0.91× | ✅ |
| websocket | 6,879 | 8,479 | 0.8113× | 0.81× | ✅ |
| timer | 206,002 | 328,200 | 0.6277× | 0.63× | ✅ |
| app | 130,332 | 141,648 | 0.9201× | 0.92× | ✅ |
| http2 | 19,855 | 21,365 | 0.9293× | 0.92× | ✅ |
| table | 223,598 | 247,602 | 0.9031× | 0.91× | ✅ |
| channel | 92,088 | 101,626 | 0.9061× | 0.9× | ✅ |
| task | 32,991 | 33,570 | 0.9827× | 0.98× | ✅ |
| mysql | 50,805 | 52,381 | 0.9699× | 0.97× | ✅ |
| http-client | 35,462 | 37,708 | 0.9404× | 0.93× | ✅ |
| gzip | 194,541 | 197,665 | 0.9842× | 0.99× | ✅ |
| websocket-deflate | 180,069 | 181,777 | 0.9906× | 0.99× | ✅ |
| tcp-length | 4,815 | 4,945 | 0.9738× | 0.96× | ✅ |
| tcp-eof | 5,264 | 10,388 | 0.5067× | 0.5× | ✅ |
| udp | 7,739 | 8,136 | 0.9512× | 0.95× | ✅ |
| connect | 18,308 | 20,601 | 0.8887× | 0.89× | ✅ |
| https | 106,646 | 109,367 | 0.9751× | 0.98× | ✅ |
| wss | 101,850 | 105,243 | 0.9678× | 0.97× | ✅ |
| atomic | 51,079 | 51,709 | 0.9878× | 0.98× | ✅ |
| process-mode | 15,900 | 17,842 | 0.8912× | 0.89× | ✅ |
| http2-concurrent | 358,230 | 422,453 | 0.8480× | 0.85× | ✅ |
| websocket-64k | 90,241 | 160,004 | 0.5640× | 0.57× | ✅ |
| websocket-fragmented | 12,168 | 17,413 | 0.6988× | 0.7× | ✅ |
| upload | 417,166 | 1,260,750 | 0.3309× | 0.34× | ✅ |
| static | 33,119 | 64,768 | 0.5113× | 0.52× | ✅ |
| client | 18,939 | 20,469 | 0.9252× | 0.93× | ✅ |
| socket | 20,152 | 21,776 | 0.9254× | 0.93× | ✅ |
| pgsql | 23,251 | 25,382 | 0.9161× | 0.92× | ✅ |
| sqlite | 23,815 | 25,929 | 0.9185× | 0.92× | ✅ |
| curl | 84,401 | 88,011 | 0.9590× | 0.97× | ✅ |
| dns | 231,757 | 234,615 | 0.9878× | 0.99× | ✅ |
| file | 109,675 | 139,967 | 0.7836× | 0.79× | ✅ |

Geometric mean 0.8399×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
