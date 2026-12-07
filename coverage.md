# Coverage of crates/

Lines of `crates/` the Cargo swoole.so ran under the PHPT corpus, the corpus apps and swoole/library's suite, measured on `6a8d471` (`tools/coverage.py`, nightly `.github/workflows/coverage.yml`). A process that exits by a signal or `_exit` records nothing.

| crate | lines | covered | entry points not reached |
| --- | ---: | ---: | ---: |
| crc32 | 41 | 0.0% | 0 |
| curl-sys | 10 | 0.0% | 0 |
| deflate | 61 | 0.0% | 0 |
| firebird-sys | 12 | 0.0% | 0 |
| protocols | 376 | 0.0% | 0 |
| ssh2 | 1,805 | 0.2% | 40 |
| phpthread | 1,721 | 0.2% | 53 |
| firebird | 1,620 | 1.2% | 0 |
| odbc | 1,039 | 3.2% | 0 |
| curl | 2,464 | 4.7% | 28 |
| phpredis | 190 | 9.5% | 3 |
| http | 4,466 | 21.5% | 0 |
| clients | 2,898 | 31.0% | 1 |
| bus | 591 | 33.5% | 0 |
| base64 | 84 | 35.7% | 0 |
| pgsql | 2,159 | 36.6% | 9 |
| error | 120 | 38.3% | 0 |
| ports | 1,746 | 38.5% | 0 |
| server | 12,779 | 41.7% | 0 |
| phpprocess | 2,068 | 42.0% | 26 |
| error-ffi | 114 | 42.1% | 6 |
| phpruntime | 2,979 | 48.0% | 9 |
| phplocks | 456 | 48.7% | 20 |
| phpserver | 4,783 | 49.6% | 29 |
| phpclients | 7,723 | 49.8% | 41 |
| inflate | 150 | 50.0% | 0 |
| phpcoroutines | 2,961 | 51.6% | 20 |
| hooks | 4,568 | 52.7% | 11 |
| corebase | 23,542 | 53.2% | 3 |
| sqlite | 472 | 53.4% | 0 |
| phphttp | 7,121 | 54.1% | 12 |
| oci | 1,462 | 54.7% | 0 |
| framing | 388 | 55.4% | 0 |
| phpevents | 733 | 56.3% | 4 |
| zlib | 114 | 57.9% | 0 |
| phpswoole | 1,821 | 60.0% | 11 |
| locale | 117 | 61.5% | 0 |
| phpstubs | 18 | 66.7% | 0 |
| zend | 4,008 | 67.3% | 7 |
| phphttp2 | 1,299 | 68.4% | 3 |
| websocket | 410 | 69.5% | 0 |
| phpcollections | 710 | 74.9% | 5 |
| httpbindings | 239 | 75.3% | 0 |
| phptimer | 165 | 75.8% | 1 |
| http2 | 775 | 76.3% | 0 |
| brotli | 95 | 86.3% | 0 |
| ext | 3 | 100.0% | 0 |
| ffi | 20 | 100.0% | 0 |
| **crates/** | 103,496 | 45.0% | 342 |

# Entry points no run reached

`zif_`/`zim_` handlers and `swr_v1_` exports whose counter stayed zero, per crate: candidates for targeted differential tests ([#2249](https://github.com/appwrite-labs/swoole-rs/issues/2249)).

## clients

- `swr_v1_clients_address_verify`

## corebase

- `swr_v1_core_format_result`
- `swr_v1_coroutine_scheduler_get`
- `swr_v1_logger_put`

## curl

- `swr_v1_curl_create_handle`
- `swr_v1_curl_get_handle`
- `swr_v1_curl_handle_leave_multi`
- `swr_v1_curl_multi_free`
- `zif_swoole_native_curl_close`
- `zif_swoole_native_curl_copy_handle`
- `zif_swoole_native_curl_errno`
- `zif_swoole_native_curl_error`
- `zif_swoole_native_curl_escape`
- `zif_swoole_native_curl_exec`
- `zif_swoole_native_curl_getinfo`
- `zif_swoole_native_curl_init`
- `zif_swoole_native_curl_multi_add_handle`
- `zif_swoole_native_curl_multi_close`
- `zif_swoole_native_curl_multi_errno`
- `zif_swoole_native_curl_multi_exec`
- `zif_swoole_native_curl_multi_getcontent`
- `zif_swoole_native_curl_multi_info_read`
- `zif_swoole_native_curl_multi_init`
- `zif_swoole_native_curl_multi_remove_handle`
- `zif_swoole_native_curl_multi_select`
- `zif_swoole_native_curl_multi_setopt`
- `zif_swoole_native_curl_pause`
- `zif_swoole_native_curl_reset`
- `zif_swoole_native_curl_setopt`
- `zif_swoole_native_curl_setopt_array`
- `zif_swoole_native_curl_unescape`
- `zif_swoole_native_curl_upkeep`

## error-ffi

- `swr_v1_abi_version`
- `swr_v1_error_buffer`
- `swr_v1_error_message`
- `swr_v1_error_resolve`
- `swr_v1_error_strerror`
- `swr_v1_feature_bits`

## hooks

- `swr_v1_hook_co_socket_connect_host`
- `swr_v1_hook_co_socket_new`
- `swr_v1_hook_co_socket_uring`
- `swr_v1_ssh2_bound`
- `swr_v1_ssh2_cancel_waits`
- `swr_v1_ssh2_channel_wait`
- `swr_v1_ssh2_close_socket`
- `swr_v1_ssh2_is_bound`
- `swr_v1_ssh2_release_timeout`
- `swr_v1_ssh2_release_turn`
- `swr_v1_ssh2_session_timeout`

## pgsql

- `zim_PDO_PGSql_Ext_pgsqlCopyFromArray`
- `zim_PDO_PGSql_Ext_pgsqlCopyFromFile`
- `zim_PDO_PGSql_Ext_pgsqlCopyToArray`
- `zim_PDO_PGSql_Ext_pgsqlCopyToFile`
- `zim_PDO_PGSql_Ext_pgsqlGetNotify`
- `zim_PDO_PGSql_Ext_pgsqlGetPid`
- `zim_PDO_PGSql_Ext_pgsqlLOBCreate`
- `zim_PDO_PGSql_Ext_pgsqlLOBOpen`
- `zim_PDO_PGSql_Ext_pgsqlLOBUnlink`

## phpclients

- `zif_swoole_client_select`
- `zim_swoole_client_async_enableSSL`
- `zim_swoole_client_async_sleep`
- `zim_swoole_client_async_wakeup`
- `zim_swoole_client_close`
- `zim_swoole_client_connect`
- `zim_swoole_client_coro_enableSSL`
- `zim_swoole_client_coro_getpeername`
- `zim_swoole_client_coro_getsockname`
- `zim_swoole_client_coro_isConnected`
- `zim_swoole_client_coro_recvfrom`
- `zim_swoole_client_coro_sendfile`
- `zim_swoole_client_coro_sendto`
- `zim_swoole_client_coro_set`
- `zim_swoole_client_enableSSL`
- `zim_swoole_client_getSocket`
- `zim_swoole_client_getpeername`
- `zim_swoole_client_getsockname`
- `zim_swoole_client_recv`
- `zim_swoole_client_sendfile`
- `zim_swoole_client_sendto`
- `zim_swoole_client_set`
- `zim_swoole_client_shutdown`
- `zim_swoole_http_client_coro_disconnect`
- `zim_swoole_http_client_coro_getPeerCert`
- `zim_swoole_http_client_coro_ping`
- `zim_swoole_http_client_coro_recv`
- `zim_swoole_http_client_coro_setBasicAuth`
- `zim_swoole_socket_coro_export`
- `zim_swoole_socket_coro_getBoundCid`
- `zim_swoole_socket_coro_import`
- `zim_swoole_socket_coro_readVector`
- `zim_swoole_socket_coro_readVectorAll`
- `zim_swoole_socket_coro_recvLine`
- `zim_swoole_socket_coro_recvWithBuffer`
- `zim_swoole_socket_coro_sendFile`
- `zim_swoole_socket_coro_sslHandshake`
- `zim_swoole_socket_coro_writeVector`
- `zim_swoole_socket_coro_writeVectorAll`
- `zim_swoole_websocket_frame___toString`
- `zim_swoole_websocket_server_pack`

## phpcollections

- `zim_swoole_table_add`
- `zim_swoole_table_cmpdel`
- `zim_swoole_table_cmpset`
- `zim_swoole_table_getdel`
- `zim_swoole_table_update`

## phpcoroutines

- `zif_swoole_clear_dns_cache`
- `zif_swoole_coroutine_defer`
- `zif_swoole_exit`
- `zif_swoole_test_kernel_coroutine`
- `zim_swoole_canceled_exception_getReason`
- `zim_swoole_coroutine_disableScheduler`
- `zim_swoole_coroutine_enableScheduler`
- `zim_swoole_coroutine_getBackTrace`
- `zim_swoole_coroutine_getElapsed`
- `zim_swoole_coroutine_getExecuteTime`
- `zim_swoole_coroutine_isCanceled`
- `zim_swoole_coroutine_printBackTrace`
- `zim_swoole_coroutine_scheduler_parallel`
- `zim_swoole_coroutine_setTimeLimit`
- `zim_swoole_coroutine_system_getaddrinfo`
- `zim_swoole_coroutine_system_statvfs`
- `zim_swoole_coroutine_system_waitEvent`
- `zim_swoole_coroutine_system_waitSignal`
- `zim_swoole_exit_exception_getFlags`
- `zim_swoole_exit_exception_getStatus`

## phpevents

- `zif_swoole_event_defer`
- `zif_swoole_event_exit`
- `zif_swoole_event_isset`
- `zif_swoole_event_write`

## phphttp

- `zim_swoole_http_response_create`
- `zim_swoole_http_response_goaway`
- `zim_swoole_http_response_ping`
- `zim_swoole_http_response_push`
- `zim_swoole_http_response_sendHttp2File`
- `zim_swoole_http_response_sendHttp2Response`
- `zim_swoole_http_response_sendStaticFile`
- `zim_swoole_http_response_sendfile`
- `zim_swoole_http_server_coro_flushHttp2Queue`
- `zim_swoole_websocket_server_disconnect`
- `zim_swoole_websocket_server_isEstablished`
- `zim_swoole_websocket_server_ping`

## phphttp2

- `zim_swoole_http2_client_coro_goaway`
- `zim_swoole_http2_client_coro_read`
- `zim_swoole_http2_client_coro_write`

## phplocks

- `zim_swoole_coroutine_lock___construct`
- `zim_swoole_coroutine_lock_lock`
- `zim_swoole_coroutine_lock_unlock`
- `zim_swoole_thread_atomic___construct`
- `zim_swoole_thread_atomic_add`
- `zim_swoole_thread_atomic_cmpset`
- `zim_swoole_thread_atomic_get`
- `zim_swoole_thread_atomic_long___construct`
- `zim_swoole_thread_atomic_long_add`
- `zim_swoole_thread_atomic_long_cmpset`
- `zim_swoole_thread_atomic_long_get`
- `zim_swoole_thread_atomic_long_set`
- `zim_swoole_thread_atomic_long_sub`
- `zim_swoole_thread_atomic_set`
- `zim_swoole_thread_atomic_sub`
- `zim_swoole_thread_atomic_wait`
- `zim_swoole_thread_atomic_wakeup`
- `zim_swoole_thread_lock___construct`
- `zim_swoole_thread_lock_lock`
- `zim_swoole_thread_lock_unlock`

## phpprocess

- `zim_swoole_process_alarm`
- `zim_swoole_process_close`
- `zim_swoole_process_daemon`
- `zim_swoole_process_exec`
- `zim_swoole_process_exit`
- `zim_swoole_process_exportSocket`
- `zim_swoole_process_freeQueue`
- `zim_swoole_process_getAffinity`
- `zim_swoole_process_getPriority`
- `zim_swoole_process_pool_detach`
- `zim_swoole_process_pool_getProcess`
- `zim_swoole_process_pool_listen`
- `zim_swoole_process_pool_shutdown`
- `zim_swoole_process_pool_stop`
- `zim_swoole_process_pool_write`
- `zim_swoole_process_pop`
- `zim_swoole_process_push`
- `zim_swoole_process_read`
- `zim_swoole_process_set`
- `zim_swoole_process_setAffinity`
- `zim_swoole_process_setBlocking`
- `zim_swoole_process_setPriority`
- `zim_swoole_process_setTimeout`
- `zim_swoole_process_statQueue`
- `zim_swoole_process_useQueue`
- `zim_swoole_process_write`

## phpredis

- `zim_swoole_redis_server_format`
- `zim_swoole_redis_server_getHandler`
- `zim_swoole_redis_server_setHandler`

## phpruntime

- `swr_v1_phpruntime_socket_cast`
- `swr_v1_phpruntime_stdio_option`
- `zif_swoole_putenv`
- `zif_swoole_sleep`
- `zif_swoole_stream_select`
- `zif_swoole_stream_socket_pair`
- `zif_swoole_time_nanosleep`
- `zif_swoole_time_sleep_until`
- `zif_swoole_unsafe_function`

## phpserver

- `zim_swoole_connection_iterator_current`
- `zim_swoole_connection_iterator_key`
- `zim_swoole_connection_iterator_next`
- `zim_swoole_server_addCommand`
- `zim_swoole_server_close`
- `zim_swoole_server_command`
- `zim_swoole_server_finish`
- `zim_swoole_server_getManagerPid`
- `zim_swoole_server_getMasterPid`
- `zim_swoole_server_getWorkerId`
- `zim_swoole_server_getWorkerPid`
- `zim_swoole_server_getWorkerStatus`
- `zim_swoole_server_listen`
- `zim_swoole_server_pause`
- `zim_swoole_server_port___construct`
- `zim_swoole_server_port_getCallback`
- `zim_swoole_server_reload`
- `zim_swoole_server_resume`
- `zim_swoole_server_sendMessage`
- `zim_swoole_server_sendfile`
- `zim_swoole_server_sendto`
- `zim_swoole_server_sendwait`
- `zim_swoole_server_stats`
- `zim_swoole_server_stop`
- `zim_swoole_server_taskCo`
- `zim_swoole_server_taskWaitMulti`
- `zim_swoole_server_task_finish`
- `zim_swoole_server_task_pack`
- `zim_swoole_server_task_unpack`

## phpswoole

- `zif_swoole_async_dns_lookup_coro`
- `zif_swoole_errno`
- `zif_swoole_error_log_ex`
- `zif_swoole_get_local_ip`
- `zif_swoole_get_local_mac`
- `zif_swoole_ignore_error`
- `zif_swoole_set_process_name`
- `zif_swoole_substr_json_decode`
- `zif_swoole_substr_unserialize`
- `zif_swoole_version`
- `zim_swoole_sendfile___construct`

## phpthread

- `zim_swoole_thread___construct`
- `zim_swoole_thread_activeCount`
- `zim_swoole_thread_arraylist___construct`
- `zim_swoole_thread_arraylist_clean`
- `zim_swoole_thread_arraylist_count`
- `zim_swoole_thread_arraylist_decr`
- `zim_swoole_thread_arraylist_find`
- `zim_swoole_thread_arraylist_incr`
- `zim_swoole_thread_arraylist_offsetExists`
- `zim_swoole_thread_arraylist_offsetGet`
- `zim_swoole_thread_arraylist_offsetSet`
- `zim_swoole_thread_arraylist_offsetUnset`
- `zim_swoole_thread_arraylist_sort`
- `zim_swoole_thread_arraylist_toArray`
- `zim_swoole_thread_barrier___construct`
- `zim_swoole_thread_barrier_wait`
- `zim_swoole_thread_detach`
- `zim_swoole_thread_getAffinity`
- `zim_swoole_thread_getArguments`
- `zim_swoole_thread_getExitStatus`
- `zim_swoole_thread_getId`
- `zim_swoole_thread_getInfo`
- `zim_swoole_thread_getNativeId`
- `zim_swoole_thread_getPriority`
- `zim_swoole_thread_getResult`
- `zim_swoole_thread_isAlive`
- `zim_swoole_thread_join`
- `zim_swoole_thread_joinable`
- `zim_swoole_thread_map___construct`
- `zim_swoole_thread_map_add`
- `zim_swoole_thread_map_clean`
- `zim_swoole_thread_map_count`
- `zim_swoole_thread_map_decr`
- `zim_swoole_thread_map_find`
- `zim_swoole_thread_map_incr`
- `zim_swoole_thread_map_keys`
- `zim_swoole_thread_map_offsetExists`
- `zim_swoole_thread_map_offsetGet`
- `zim_swoole_thread_map_offsetSet`
- `zim_swoole_thread_map_offsetUnset`
- `zim_swoole_thread_map_sort`
- `zim_swoole_thread_map_toArray`
- `zim_swoole_thread_map_update`
- `zim_swoole_thread_map_values`
- `zim_swoole_thread_queue___construct`
- `zim_swoole_thread_queue_clean`
- `zim_swoole_thread_queue_count`
- `zim_swoole_thread_queue_pop`
- `zim_swoole_thread_queue_push`
- `zim_swoole_thread_setAffinity`
- `zim_swoole_thread_setName`
- `zim_swoole_thread_setPriority`
- `zim_swoole_thread_yield`

## phptimer

- `zif_swoole_timer_info`

## ssh2

- `zif_ssh2_auth_agent`
- `zif_ssh2_auth_hostbased_file`
- `zif_ssh2_auth_none`
- `zif_ssh2_auth_password`
- `zif_ssh2_auth_pubkey`
- `zif_ssh2_auth_pubkey_file`
- `zif_ssh2_connect`
- `zif_ssh2_disconnect`
- `zif_ssh2_exec`
- `zif_ssh2_fetch_stream`
- `zif_ssh2_fingerprint`
- `zif_ssh2_forward_accept`
- `zif_ssh2_forward_listen`
- `zif_ssh2_hostkey`
- `zif_ssh2_keepalive_config`
- `zif_ssh2_keepalive_send`
- `zif_ssh2_methods_negotiated`
- `zif_ssh2_publickey_add`
- `zif_ssh2_publickey_init`
- `zif_ssh2_publickey_list`
- `zif_ssh2_publickey_remove`
- `zif_ssh2_scp_recv`
- `zif_ssh2_scp_send`
- `zif_ssh2_send_eof`
- `zif_ssh2_send_signal`
- `zif_ssh2_set_timeout`
- `zif_ssh2_sftp`
- `zif_ssh2_sftp_chmod`
- `zif_ssh2_sftp_lstat`
- `zif_ssh2_sftp_mkdir`
- `zif_ssh2_sftp_readlink`
- `zif_ssh2_sftp_realpath`
- `zif_ssh2_sftp_rename`
- `zif_ssh2_sftp_rmdir`
- `zif_ssh2_sftp_stat`
- `zif_ssh2_sftp_symlink`
- `zif_ssh2_sftp_unlink`
- `zif_ssh2_shell`
- `zif_ssh2_shell_resize`
- `zif_ssh2_tunnel`

## zend

- `swr_v1_curl_check_handle`
- `swr_v1_phphelpers_class_alias`
- `swr_v1_phpruntime_plain_fdopen_mode`
- `swr_v1_phpruntime_plain_metadata`
- `swr_v1_phpruntime_stdio_read`
- `swr_v1_phpruntime_stdio_write`
- `swr_v1_phpruntime_stream_from_socket`
