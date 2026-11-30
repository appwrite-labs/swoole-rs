# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `a1f1384` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,934 | 15,741 | 0.8852× | 0.89× | ✅ |
| echo-1k | 17,003 | 18,711 | 0.9087× | 0.91× | ✅ |
| json | 22,256 | 23,652 | 0.9410× | 0.95× | ✅ |
| service-health | 16,557 | 18,349 | 0.9023× | 0.91× | ✅ |
| websocket | 6,881 | 8,479 | 0.8116× | 0.81× | ✅ |
| timer | 205,915 | 328,268 | 0.6273× | 0.63× | ✅ |
| app | 130,399 | 141,750 | 0.9199× | 0.92× | ✅ |
| http2 | 19,859 | 21,365 | 0.9295× | 0.92× | ✅ |
| table | 223,085 | 247,602 | 0.9010× | 0.91× | ✅ |
| channel | 92,150 | 101,626 | 0.9068× | 0.9× | ✅ |
| task | 33,065 | 33,574 | 0.9848× | 0.98× | ✅ |
| mysql | 50,804 | 52,385 | 0.9698× | 0.97× | ✅ |
| http-client | 35,511 | 37,713 | 0.9416× | 0.93× | ✅ |
| gzip | 194,536 | 197,662 | 0.9842× | 0.99× | ✅ |
| websocket-deflate | 180,098 | 181,777 | 0.9908× | 0.99× | ✅ |
| tcp-length | 4,814 | 4,945 | 0.9736× | 0.96× | ✅ |
| tcp-eof | 5,263 | 10,385 | 0.5068× | 0.5× | ✅ |
| udp | 7,739 | 8,137 | 0.9512× | 0.95× | ✅ |
| connect | 18,307 | 20,601 | 0.8886× | 0.89× | ✅ |
| https | 106,715 | 109,370 | 0.9757× | 0.98× | ✅ |
| wss | 101,918 | 105,239 | 0.9684× | 0.97× | ✅ |
| atomic | 51,079 | 51,709 | 0.9878× | 0.98× | ✅ |
| process-mode | 15,868 | 17,834 | 0.8898× | 0.89× | ✅ |
| http2-concurrent | 358,650 | 422,454 | 0.8490× | 0.85× | ✅ |
| websocket-64k | 90,240 | 160,003 | 0.5640× | 0.57× | ✅ |
| websocket-fragmented | 12,167 | 17,414 | 0.6987× | 0.7× | ✅ |
| upload | 417,164 | 1,260,750 | 0.3309× | 0.34× | ✅ |
| static | 33,203 | 64,797 | 0.5124× | 0.52× | ✅ |
| client | 18,941 | 20,469 | 0.9253× | 0.93× | ✅ |
| socket | 20,152 | 21,775 | 0.9254× | 0.93× | ✅ |
| pgsql | 23,236 | 25,379 | 0.9156× | 0.92× | ✅ |
| sqlite | 23,829 | 25,929 | 0.9190× | 0.92× | ✅ |
| curl | 84,367 | 88,012 | 0.9586× | 0.97× | ✅ |
| dns | 231,502 | 234,808 | 0.9859× | 0.99× | ✅ |
| file | 110,302 | 140,055 | 0.7876× | 0.79× | ✅ |

Geometric mean 0.8401×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
