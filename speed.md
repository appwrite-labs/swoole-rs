# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `ba4995b` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 14,015 | 15,745 | 0.8901× | 0.89× | ✅ |
| echo-1k | 17,057 | 18,711 | 0.9116× | 0.91× | ✅ |
| json | 22,332 | 23,652 | 0.9442× | 0.95× | ✅ |
| service-health | 16,638 | 18,353 | 0.9066× | 0.91× | ✅ |
| websocket | 6,974 | 8,479 | 0.8226× | 0.81× | ✅ |
| timer | 206,039 | 328,163 | 0.6279× | 0.63× | ✅ |
| app | 131,020 | 141,670 | 0.9248× | 0.92× | ✅ |
| http2 | 19,961 | 21,365 | 0.9343× | 0.92× | ✅ |
| table | 224,126 | 247,602 | 0.9052× | 0.91× | ✅ |
| channel | 92,235 | 101,626 | 0.9076× | 0.9× | ✅ |
| task | 33,048 | 33,464 | 0.9876× | 0.98× | ✅ |
| mysql | 50,846 | 52,164 | 0.9747× | 0.97× | ✅ |
| http-client | 35,581 | 37,695 | 0.9439× | 0.93× | ✅ |
| gzip | 194,459 | 197,424 | 0.9850× | 0.99× | ✅ |
| websocket-deflate | 180,095 | 181,596 | 0.9917× | 0.99× | ✅ |
| tcp-length | 4,792 | 4,922 | 0.9737× | 0.96× | ✅ |
| tcp-eof | 5,264 | 10,365 | 0.5079× | 0.5× | ✅ |
| udp | 7,716 | 8,114 | 0.9510× | 0.95× | ✅ |
| connect | 18,665 | 20,601 | 0.9060× | 0.89× | ✅ |
| https | 106,895 | 109,359 | 0.9775× | 0.98× | ✅ |
| wss | 102,108 | 105,233 | 0.9703× | 0.97× | ✅ |
| atomic | 51,152 | 51,709 | 0.9892× | 0.98× | ✅ |
| process-mode | 16,041 | 17,842 | 0.8990× | 0.89× | ✅ |
| http2-concurrent | 360,541 | 422,460 | 0.8534× | 0.85× | ✅ |
| websocket-64k | 90,330 | 159,999 | 0.5646× | 0.57× | ✅ |
| websocket-fragmented | 11,418 | 17,410 | 0.6558× | 0.65× | ✅ |
| upload | 417,634 | 1,260,750 | 0.3313× | 0.34× | ✅ |
| static | 33,487 | 64,921 | 0.5158× | 0.52× | ✅ |
| client | 19,035 | 20,469 | 0.9299× | 0.93× | ✅ |
| socket | 20,248 | 21,776 | 0.9299× | 0.93× | ✅ |
| pgsql | 23,312 | 25,377 | 0.9186× | 0.92× | ✅ |
| sqlite | 23,960 | 25,929 | 0.9241× | 0.92× | ✅ |
| curl | 84,281 | 87,835 | 0.9595× | 0.96× | ✅ |
| dns | 231,656 | 234,720 | 0.9869× | 0.99× | ✅ |
| file | 111,818 | 139,969 | 0.7989× | 0.79× | ✅ |

Geometric mean 0.8420×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
