# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `54641f6` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 14,027 | 15,796 | 0.8880× | 0.89× | ✅ |
| echo-1k | 17,090 | 18,762 | 0.9109× | 0.91× | ✅ |
| json | 22,344 | 23,703 | 0.9427× | 0.95× | ✅ |
| service-health | 16,623 | 18,353 | 0.9058× | 0.91× | ✅ |
| websocket | 7,018 | 8,502 | 0.8255× | 0.81× | ✅ |
| timer | 205,966 | 328,264 | 0.6274× | 0.63× | ✅ |
| app | 130,624 | 141,683 | 0.9219× | 0.92× | ✅ |
| http2 | 19,952 | 21,366 | 0.9339× | 0.92× | ✅ |
| table | 224,179 | 247,154 | 0.9070× | 0.91× | ✅ |
| channel | 92,220 | 101,630 | 0.9074× | 0.9× | ✅ |
| task | 33,138 | 33,574 | 0.9870× | 0.98× | ✅ |
| mysql | 50,919 | 52,384 | 0.9720× | 0.97× | ✅ |
| http-client | 35,593 | 37,709 | 0.9439× | 0.93× | ✅ |
| gzip | 194,588 | 197,661 | 0.9844× | 0.99× | ✅ |
| websocket-deflate | 180,170 | 181,773 | 0.9912× | 0.99× | ✅ |
| tcp-length | 4,817 | 4,948 | 0.9736× | 0.96× | ✅ |
| tcp-eof | 5,289 | 10,388 | 0.5092× | 0.5× | ✅ |
| udp | 7,741 | 8,136 | 0.9514× | 0.95× | ✅ |
| connect | 18,586 | 20,601 | 0.9022× | 0.89× | ✅ |
| https | 106,901 | 109,370 | 0.9774× | 0.98× | ✅ |
| wss | 102,133 | 105,243 | 0.9705× | 0.97× | ✅ |
| atomic | 51,141 | 51,709 | 0.9890× | 0.98× | ✅ |
| process-mode | 16,051 | 17,839 | 0.8998× | 0.89× | ✅ |
| http2-concurrent | 360,843 | 422,468 | 0.8541× | 0.85× | ✅ |
| websocket-64k | 84,963 | 160,003 | 0.5310× | 0.57× | ✅ |
| websocket-fragmented | 11,407 | 17,410 | 0.6552× | 0.65× | ✅ |
| upload | 417,644 | 1,260,757 | 0.3313× | 0.34× | ✅ |
| static | 33,306 | 64,816 | 0.5138× | 0.52× | ✅ |
| client | 19,029 | 20,466 | 0.9298× | 0.93× | ✅ |
| socket | 20,233 | 21,776 | 0.9291× | 0.93× | ✅ |
| pgsql | 23,327 | 25,376 | 0.9193× | 0.92× | ✅ |
| sqlite | 23,895 | 25,929 | 0.9216× | 0.92× | ✅ |
| curl | 84,267 | 88,010 | 0.9575× | 0.96× | ✅ |
| dns | 231,416 | 234,651 | 0.9862× | 0.99× | ✅ |
| file | 110,168 | 139,966 | 0.7871× | 0.79× | ✅ |

Geometric mean 0.8397×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
