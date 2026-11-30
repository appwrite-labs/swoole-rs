/*
  +----------------------------------------------------------------------+
  | Copyright (c) The PHP Group                                          |
  +----------------------------------------------------------------------+
  | This source file is subject to version 3.01 of the PHP license,      |
  | that is bundled with this package in the file LICENSE, and is        |
  | available through the world-wide-web at the following url:           |
  | https://www.php.net/license/3_01.txt                                 |
  | If you did not receive a copy of the PHP license and are unable to   |
  | obtain it through the world-wide-web, please send a note to          |
  | license@php.net so we can mail you a copy immediately.               |
  +----------------------------------------------------------------------+
  | Author: Wez Furlong <wez@php.net>                                    |
  +----------------------------------------------------------------------+
*/

#ifndef PHP_PDO_SQLITE_INT_H
#define PHP_PDO_SQLITE_INT_H

/* Only with --enable-swoole-sqlite: sqlite3.h comes from the system's SQLite. */
#ifdef SW_USE_SQLITE

#include <sqlite3.h>

enum pdo_sqlite_transaction_mode {
	PDO_SQLITE_TRANSACTION_MODE_DEFERRED = 0,
	PDO_SQLITE_TRANSACTION_MODE_IMMEDIATE = 1,
	PDO_SQLITE_TRANSACTION_MODE_EXCLUSIVE = 2
};

typedef struct {
	const char *file;
	int line;
	unsigned int errcode;
	char *errmsg;
} pdo_sqlite_error_info;

#if PHP_VERSION_ID >= 80400
/* Pdo\Sqlite is pdo_sqlite's class, and its methods (createFunction, createCollation, ...)
 * keep their callables on the handle: the handle has pdo_sqlite's layout of this PHP, and
 * sqlite_driver.c releases what they leave. */
#if PHP_VERSION_ID >= 80500
typedef zend_string *pdo_sqlite_name;
#else
typedef const char *pdo_sqlite_name;
#endif

struct pdo_sqlite_func {
	struct pdo_sqlite_func *next;
	int argc;
	pdo_sqlite_name funcname;
	zend_fcall_info_cache func;
	zend_fcall_info_cache step;
	zend_fcall_info_cache fini;
};

struct pdo_sqlite_collation {
	struct pdo_sqlite_collation *next;
	pdo_sqlite_name name;
	zend_fcall_info_cache callback;
};
#endif

typedef struct {
	sqlite3 *db;
	pdo_sqlite_error_info einfo;
#if PHP_VERSION_ID >= 80400
	struct pdo_sqlite_func *funcs;
	struct pdo_sqlite_collation *collations;
#endif
#if PHP_VERSION_ID >= 80500
	zend_fcall_info_cache authorizer_fcc;
#endif
	enum pdo_sqlite_transaction_mode transaction_mode;
} pdo_sqlite_db_handle;

typedef struct {
	pdo_sqlite_db_handle 	*H;
	sqlite3_stmt *stmt;
	uint8_t cursor; /* crates/sqlite owns the prefetched and done bits */
} pdo_sqlite_stmt;

extern int _pdo_sqlite_error(pdo_dbh_t *dbh, pdo_stmt_t *stmt, const char *file, int line);
#define pdo_sqlite_error(s) _pdo_sqlite_error(s, NULL, __FILE__, __LINE__)
#define pdo_sqlite_error_stmt(s) _pdo_sqlite_error(stmt->dbh, stmt, __FILE__, __LINE__)

extern const struct pdo_stmt_methods swoole_sqlite_stmt_methods;

enum {
	PDO_SQLITE_ATTR_OPEN_FLAGS = PDO_ATTR_DRIVER_SPECIFIC,
	PDO_SQLITE_ATTR_READONLY_STATEMENT,
	PDO_SQLITE_ATTR_EXTENDED_RESULT_CODES,
	PDO_SQLITE_ATTR_BUSY_STATEMENT,
	PDO_SQLITE_ATTR_EXPLAIN_STATEMENT,
	PDO_SQLITE_ATTR_TRANSACTION_MODE
};

#endif /* SW_USE_SQLITE */
#endif /* PHP_PDO_SQLITE_INT_H */
