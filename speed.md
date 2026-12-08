# Speed vs upstream Swoole

Callgrind instructions per request (lower is better), measured by the merge tier on `245cf64` (`benchmarks/callgrind.py`, 1000 requests). Ratio is the Cargo build ÷ upstream: below 1.00× is faster than upstream. The limit is `benchmarks/callgrind_limits/`; ✅ beats upstream, ➖ within the limit, ❌ over it.

| workload | cargo | upstream | ratio | limit | |
| --- | ---: | ---: | ---: | ---: | --- |
| plaintext | 14,031 | 15,795 | 0.8883× | 0.89× | ✅ |
| echo-1k | 17,083 | 18,757 | 0.9107× | 0.91× | ✅ |
| json | 22,276 | 23,633 | 0.9426× | 0.95× | ✅ |
| service-health | 16,633 | 18,355 | 0.9062× | 0.91× | ✅ |
| websocket | 7,017 | 8,509 | 0.8247× | 0.82× | ✅ |
| timer | 206,006 | 327,512 | 0.6290× | 0.63× | ✅ |
| app | 130,420 | 141,545 | 0.9214× | 0.92× | ✅ |
| http2 | 19,946 | 21,351 | 0.9342× | 0.92× | ✅ |
| table | 222,581 | 247,212 | 0.9004× | 0.91× | ✅ |
| channel | 92,222 | 101,618 | 0.9075× | 0.9× | ✅ |
| task | 33,085 | 33,521 | 0.9870× | 0.98× | ✅ |
| mysql | 50,849 | 52,291 | 0.9724× | 0.97× | ✅ |
| http-client | 35,599 | 37,712 | 0.9440× | 0.93× | ✅ |
| gzip | 194,602 | 197,661 | 0.9845× | 0.99× | ✅ |
| websocket-deflate | 180,170 | 181,773 | 0.9912× | 0.99× | ✅ |
| tcp-length | 4,817 | 4,945 | 0.9742× | 0.96× | ✅ |
| tcp-eof | 5,289 | 10,388 | 0.5092× | 0.5× | ✅ |
| udp | 7,746 | 8,136 | 0.9520× | 0.95× | ✅ |
| connect | 18,591 | 20,593 | 0.9028× | 0.89× | ✅ |
| https | 106,893 | 109,369 | 0.9774× | 0.98× | ✅ |
| wss | 102,133 | 105,253 | 0.9704× | 0.97× | ✅ |
| atomic | 51,143 | 51,703 | 0.9892× | 0.98× | ✅ |
| process-mode | 16,047 | 17,839 | 0.8996× | 0.89× | ✅ |
| http2-concurrent | 361,075 | 422,109 | 0.8554× | 0.85× | ✅ |
| websocket-64k | 84,960 | 160,011 | 0.5310× | 0.54× | ✅ |
| websocket-fragmented | 11,410 | 17,416 | 0.6551× | 0.65× | ✅ |
| upload | 417,563 | 1,260,676 | 0.3312× | 0.34× | ✅ |
| static | 33,335 | 64,854 | 0.5140× | 0.52× | ✅ |
| client | 19,036 | 20,468 | 0.9301× | 0.93× | ✅ |
| socket | 20,251 | 21,786 | 0.9295× | 0.93× | ✅ |
| pgsql | 23,284 | 25,378 | 0.9175× | 0.92× | ✅ |
| sqlite | 23,886 | 25,891 | 0.9226× | 0.92× | ✅ |
| curl | 84,402 | 88,172 | 0.9572× | 0.96× | ✅ |
| dns | 231,122 | 235,000 | 0.9835× | 0.99× | ✅ |
| file | 110,137 | 140,038 | 0.7865× | 0.79× | ✅ |

Geometric mean 0.8396×. Goal: ≤ 1.00× on every workload ([#1894](https://github.com/appwrite-labs/swoole-rs/issues/1894)).
