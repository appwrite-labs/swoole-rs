# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `2426c2d` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 13,904 | 15,796 | 0.8802× | 0.89× | ✅ |
| echo-1k | 16,966 | 18,757 | 0.9045× | 0.91× | ✅ |
| json | 22,148 | 23,633 | 0.9372× | 0.95× | ✅ |
| service-health | 16,505 | 18,351 | 0.8994× | 0.91× | ✅ |
| websocket | 7,001 | 8,498 | 0.8239× | 0.82× | ✅ |
| timer | 206,004 | 327,485 | 0.6290× | 0.63× | ✅ |
| app | 130,072 | 141,530 | 0.9190× | 0.92× | ✅ |
| http2 | 20,001 | 21,354 | 0.9366× | 0.92× | ✅ |
| table | 222,452 | 247,216 | 0.8998× | 0.91× | ✅ |
| channel | 92,057 | 101,622 | 0.9059× | 0.9× | ✅ |
| task | 32,927 | 33,524 | 0.9822× | 0.98× | ✅ |
| mysql | 50,715 | 52,290 | 0.9699× | 0.97× | ✅ |
| http-client | 35,543 | 37,707 | 0.9426× | 0.93× | ✅ |
| gzip | 194,741 | 197,665 | 0.9852× | 0.99× | ✅ |
| websocket-deflate | 180,134 | 181,777 | 0.9910× | 0.99× | ✅ |
| tcp-length | 4,806 | 4,948 | 0.9713× | 0.96× | ✅ |
| tcp-eof | 5,168 | 10,397 | 0.4971× | 0.5× | ✅ |
| udp | 7,735 | 8,136 | 0.9506× | 0.95× | ✅ |
| connect | 18,604 | 20,593 | 0.9034× | 0.89× | ✅ |
| https | 106,751 | 109,367 | 0.9761× | 0.98× | ✅ |
| wss | 102,117 | 105,233 | 0.9704× | 0.97× | ✅ |
| atomic | 51,017 | 51,700 | 0.9868× | 0.98× | ✅ |
| process-mode | 15,900 | 17,839 | 0.8913× | 0.89× | ✅ |
| http2-concurrent | 359,635 | 422,099 | 0.8520× | 0.85× | ✅ |
| websocket-64k | 84,927 | 160,003 | 0.5308× | 0.54× | ✅ |
| websocket-fragmented | 11,338 | 17,412 | 0.6512× | 0.65× | ✅ |
| upload | 417,428 | 1,260,672 | 0.3311× | 0.34× | ✅ |
| static | 33,279 | 64,785 | 0.5137× | 0.52× | ✅ |
| client | 18,912 | 20,468 | 0.9240× | 0.93× | ✅ |
| socket | 20,108 | 21,774 | 0.9235× | 0.93× | ✅ |
| pgsql | 23,182 | 25,409 | 0.9124× | 0.92× | ✅ |
| sqlite | 23,746 | 25,916 | 0.9163× | 0.92× | ✅ |
| curl | 84,313 | 87,879 | 0.9594× | 0.96× | ✅ |
| dns | 231,203 | 234,364 | 0.9865× | 0.99× | ✅ |
| file | 104,106 | 134,258 | 0.7754× | 0.79× | ✅ |

Geometric mean 0.8366×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
