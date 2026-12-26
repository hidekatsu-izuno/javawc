import java.lang.reflect.*;
import java.sql.*;
import java.util.*;
import javax.sql.rowset.*;
import javax.sql.rowset.spi.SyncProviderException;
import javax.sql.rowset.spi.SyncResolver;

// Check the actual JDBC calls, without needing a host database in the guest.
public class RowSetWriterProbe implements InvocationHandler {
    final List<Object> parameters = new ArrayList<>();
    String sql, query;
    final List<Object> keys = new ArrayList<>();
    boolean selecting;
    int queryCloses;
    CachedRowSet matches;
    Object metadata, statement;
    String separator = ".";
    boolean prefix = true;
    String quote;
    int metadataCalls, keywordCalls, quoteCalls, prepares, reusedSql;
    String keywords = "";
    int count = 1, commits, rollbacks, closes, writes;
    boolean autoCommit = true, fail, rollbackFails, commitFails;
    SQLException executionError;
    int[] counts;
    int position;
    int releases, partialRollbacks;
    Savepoint point;

    static void check(boolean ok) {
        if (!ok) throw new AssertionError();
    }
    public Object invoke(Object p, Method m, Object[] a) throws Throwable {
        return dispatch(p, m.getName(), a);
    }
    Object dispatch(Object p, String name, Object[] a) throws SQLException {
        switch (name) {
            case "getMetaData":
                metadataCalls++;
                if (metadata == null) metadata = Drivers.create(DatabaseMetaData.class, this);
                return metadata;
            case "getSQLKeywords": keywordCalls++; return keywords;
            case "getIdentifierQuoteString": quoteCalls++; return quote;
            case "getCatalogSeparator": return separator;
            case "isCatalogAtStart": return prefix;
            case "getAutoCommit": return autoCommit;
            case "setAutoCommit": autoCommit = (Boolean)a[0]; return null;
            case "prepareStatement":
                prepares++;
                check(!autoCommit);
                selecting = ((String)a[0]).startsWith("SELECT ");
                if (selecting) {
                    query = (String)a[0];
                    keys.clear();
                    return statement;
                }
                if (sql == a[0]) reusedSql++;
                sql = (String)a[0];
                parameters.clear();
                if (statement == null) statement = Drivers.create(PreparedStatement.class, this);
                return statement;
            case "setObject": case "setNull":
                if (selecting) {
                    check((Integer)a[0] == keys.size()+1);
                    keys.add(a[1]);
                    return null;
                }
                check((Integer)a[0] == parameters.size()+1);
                parameters.add(name.equals("setNull") ? null : a[1]);
                return null;
            case "executeQuery":
                check(selecting);
                if (matches == null) return RowSetProvider.newFactory().createCachedRowSet();
                matches.beforeFirst();
                return matches;
            case "executeUpdate":
                writes++;
                if (counts != null) {
                    int result = counts[position++];
                    if (result == -1) throw new SQLException("constraint", "23505");
                    if (result == -2) throw new SQLException("connection", "08006");
                    return result;
                }
                if (executionError != null) throw executionError;
                if (fail) throw new SQLException("duplicate key", "23505");
                return count;
            case "commit":
                if (commitFails) throw new SQLException("commit rejected", "40001");
                commits++;
                return null;
            case "setSavepoint":
                check(!autoCommit && point == null);
                return point = new Savepoint() {
                    public int getSavepointId() { return 1; }
                    public String getSavepointName() { return "resolution"; }
                };
            case "releaseSavepoint":
                check(point != null && a[0] == point);
                releases++;
                point = null;
                return null;
            case "rollback":
                if (a != null && a.length == 1) {
                    check(point != null && a[0] == point);
                    partialRollbacks++;
                    return null;
                }
                rollbacks++;
                if (rollbackFails) throw new SQLException("lost connection");
                return null;
            case "close":
                check(!(p instanceof Connection));
                if (selecting) queryCloses++;
                else closes++;
                return null;
            default: throw new AssertionError(name);
        }
    }

    static void conflict(CachedRowSet rows, Connection db, int operation) throws Exception {
        try { rows.acceptChanges(db); throw new AssertionError("accepted"); }
        catch (SyncProviderException failure) {
            SyncResolver resolver = failure.getSyncResolver();
            check(resolver.nextConflict());
            check(resolver.getRow() == 1 && resolver.getStatus() == operation);
            if (operation == SyncResolver.INSERT_ROW_CONFLICT) {
                check(resolver.getConflictValue(1) == null && resolver.getConflictValue("label") == null);
                try { resolver.getConflictValue(0); throw new AssertionError(); }
                catch (SQLException expected) {}
                try { resolver.getConflictValue(4); throw new AssertionError(); }
                catch (SQLException expected) {}
                try { resolver.getConflictValue("absent"); throw new AssertionError(); }
                catch (SQLException expected) {}
                try { resolver.setResolvedValue(1, 1); throw new AssertionError(); }
                catch (SQLException expected) {}
            }
            check(!resolver.nextConflict());
            check(resolver.previousConflict() && resolver.getStatus() == operation);
            check(!resolver.previousConflict());
        }
    }

    static SyncResolver conflicts(CachedRowSet rows, Connection db, RowSetWriterProbe calls,
                                  int... counts) throws Exception {
        int commits = calls.commits, rollbacks = calls.rollbacks, closes = calls.closes;
        calls.counts = counts;
        calls.position = 0;
        try { rows.acceptChanges(db); throw new AssertionError("accepted conflicting batch"); }
        catch (SyncProviderException expected) {
            check(calls.autoCommit && calls.commits == commits && calls.rollbacks == rollbacks + 1);
            check(calls.position == counts.length && calls.closes == closes + counts.length);
            return expected.getSyncResolver();
        } finally {
            calls.counts = null;
        }
    }

    static CachedRowSet item(RowSetMetaDataImpl meta, int n) throws Exception {
        CachedRowSet rows = RowSetProvider.newFactory().createCachedRowSet();
        rows.setMetaData(meta);
        rows.setTableName("ITEMS");
        for (int i = 0; i < n; i++) {
            rows.moveToInsertRow();
            rows.updateInt(1, 1);
            rows.updateInt(2, 3);
            if (i == 0) rows.updateNull(3);
            else rows.updateString(3, "remote");
            rows.insertRow();
            rows.moveToCurrentRow();
        }
        return rows;
    }

    static void reservedNames() throws Exception {
        RowSetWriterProbe calls = new RowSetWriterProbe();
        Connection db = (Connection)Drivers.create(Connection.class, calls);
        RowSetMetaDataImpl meta = new RowSetMetaDataImpl();
        meta.setColumnCount(3);
        meta.setColumnName(1, "vendorKey");
        meta.setColumnName(2, "KeySuffix");
        meta.setColumnName(3, "from");
        meta.setSchemaName(1, "group");
        meta.setCatalogName(1, "vendorDB");
        for (int i = 1; i <= 3; i++) meta.setColumnType(i, i == 3 ? Types.VARCHAR : Types.INTEGER);
        CachedRowSet rows = item(meta, 2);
        rows.setTableName("order");
        calls.keywords = " vendorDB , \tVENDORKEY,KeySuffixExt ,XKeySuffix ";
        calls.quote = "\"";
        rows.acceptChanges(db);
        check(calls.metadataCalls == 1 && calls.keywordCalls == 1 && calls.quoteCalls == 1);
        check(calls.writes == 2 && calls.sql.equals(
                "INSERT INTO \"vendorDB\".\"group\".\"order\" (\"vendorKey\", KeySuffix, \"from\") VALUES (?, ?, ?)"));
        calls.keywords = "KEYSUFFIX";
        calls.quote = "`";
        check(rows.first());
        rows.updateString(3, "local");
        rows.updateRow();
        rows.acceptChanges(db);
        check(calls.keywordCalls == 2 && calls.quoteCalls == 2);
        check(calls.sql.startsWith("UPDATE vendorDB.`group`.`order` SET `from` = ? WHERE vendorKey = ? AND `KeySuffix` = ?"));
    }

    static void conflictValues(RowSetMetaDataImpl meta) throws Exception {
        RowSetWriterProbe calls = new RowSetWriterProbe();
        Connection db = (Connection)Drivers.create(Connection.class, calls);
        CachedRowSet rows = item(meta, 1);
        rows.acceptChanges(db);
        check(rows.next() && calls.query == null);
        rows.updateString(3, "local");
        rows.updateRow();
        SyncResolver missing = conflicts(rows, db, calls, 0);
        check(calls.query.equals("SELECT A, B, LABEL FROM ITEMS WHERE A = ? AND B = ? AND LABEL IS NULL"));
        check(calls.keys.equals(Arrays.asList(1, 3)) && missing.nextConflict());
        try { missing.getConflictValue(3); throw new AssertionError(); }
        catch (SQLException expected) {}
        rows.setKeyColumns(new int[]{2, 1});
        calls.matches = item(meta, 2);
        SyncResolver ambiguous = conflicts(rows, db, calls, 0);
        check(calls.query.equals("SELECT A, B, LABEL FROM ITEMS WHERE B = ? AND A = ?"));
        check(calls.keys.equals(Arrays.asList(3, 1)) && ambiguous.nextConflict());
        try { ambiguous.getConflictValue(3); throw new AssertionError(); }
        catch (SQLException expected) {}
        calls.matches = item(meta, 1);
        check(calls.matches.first());
        calls.matches.updateString(3, "remote");
        calls.matches.updateRow();
        SyncResolver unique = conflicts(rows, db, calls, 0);
        check(unique.nextConflict() && calls.queryCloses == 3);
        check(unique.getConflictValue(1) == null);
        check("remote".equals(unique.getConflictValue("label")));
        try { unique.getConflictValue(4); throw new AssertionError(); }
        catch (SQLException expected) {}
        try { unique.getConflictValue("unknown"); throw new AssertionError(); }
        catch (SQLException expected) {}
        rows.acceptChanges(db);
        check("remote".equals(unique.getConflictValue(3)) && calls.queryCloses == 3);
        int writes = calls.writes;
        for (SyncResolver invalid : new SyncResolver[]{missing, ambiguous}) {
            try { invalid.setResolvedValue(3, "local"); throw new AssertionError(); }
            catch (SQLException expected) {}
        }
        try { unique.setResolvedValue(3, "other"); throw new AssertionError(); }
        catch (SQLException expected) {}
        check(calls.writes == writes);
        int commits = calls.commits, rollbacks = calls.rollbacks;
        calls.autoCommit = false;
        calls.count = 2;
        try { unique.setResolvedValue(3, "local"); throw new AssertionError(); }
        catch (SQLException expected) {}
        check(!calls.autoCommit && calls.releases == 1 && calls.partialRollbacks == 1);
        check("remote".equals(unique.getConflictValue(3)));
        calls.count = 1;
        unique.setResolvedValue(3, "local");
        check(unique.getConflictValue(3) == null && !calls.autoCommit && calls.releases == 2);
        check(calls.commits == commits && calls.rollbacks == rollbacks);
        check(calls.sql.equals("UPDATE ITEMS SET LABEL = ? WHERE A = ? AND B = ? AND LABEL = ?"));
        check(calls.parameters.equals(Arrays.asList("local", 1, 3, "remote")));
        try { unique.setResolvedValue(3, "remote"); throw new AssertionError(); }
        catch (SQLException expected) {}
        calls.autoCommit = true;
        rows.setKeyColumns(new int[]{1});
        check(rows.first());
        rows.updateInt(2, 7);
        rows.updateRow();
        calls.matches = item(meta, 1);
        check(calls.matches.first());
        calls.matches.updateInt(2, 9);
        calls.matches.updateString(3, "peer");
        calls.matches.updateRow();
        SyncResolver multi = conflicts(rows, db, calls, 0);
        check(multi.nextConflict());
        writes = calls.writes;
        multi.setResolvedValue(2, 7);
        check(calls.writes == writes && multi.getConflictValue(2) == null);
        calls.count = 0;
        calls.rollbackFails = true;
        try { multi.setResolvedValue(3, "peer"); throw new AssertionError(); }
        catch (SQLException expected) {}
        check(!calls.autoCommit && "peer".equals(multi.getConflictValue(3)));
        calls.rollbackFails = false;
        db.rollback();
        db.setAutoCommit(true);
        calls.count = 1;
        multi.setResolvedValue(3, "peer");
        check(calls.commits == commits + 1 && calls.autoCommit);
        check(calls.parameters.equals(Arrays.asList(7, "peer", 1, 9, "peer")));
    }

    static void borrowedConnection(RowSetMetaDataImpl meta) throws Exception {
        RowSetWriterProbe first = new RowSetWriterProbe(), second = new RowSetWriterProbe();
        Connection a = (Connection)Drivers.create(Connection.class, first);
        Connection b = (Connection)Drivers.create(Connection.class, second);
        CachedRowSet rows = RowSetProvider.newFactory().createCachedRowSet();
        javax.sql.RowSetInternal internal = (javax.sql.RowSetInternal)rows;
        rows.setMetaData(meta);
        rows.setTableName("ITEMS");
        rows.moveToInsertRow();
        rows.updateInt(1, 1);
        rows.updateInt(2, 1);
        rows.updateString(3, "old");
        rows.insertRow();
        rows.moveToCurrentRow();
        rows.acceptChanges(a);
        check(internal.getConnection() == a && rows.first());
        rows.updateString(3, "new");
        rows.updateRow();
        second.commitFails = true;
        try { rows.acceptChanges(b); throw new AssertionError("commit accepted"); }
        catch (SyncProviderException expected) {
            check(!expected.getSyncResolver().nextConflict());
        }
        check(internal.getConnection() == b && second.autoCommit && second.rollbacks == 1);
        check(rows.first() && rows.rowUpdated() && rows.columnUpdated(3));
        second.commitFails = false;
        rows.acceptChanges();
        check(first.writes == 1 && first.commits == 1 && first.rollbacks == 0);
        check(second.writes == 2 && second.closes == 2 && second.commits == 1);
        check(second.parameters.equals(Arrays.asList("new", 1, 1, "old")));
        check(internal.getConnection() == b && rows.first() && !rows.rowUpdated());
    }

    static void multipleConflicts(RowSetMetaDataImpl meta) throws Exception {
        RowSetWriterProbe calls = new RowSetWriterProbe();
        Connection db = (Connection)Drivers.create(Connection.class, calls);
        CachedRowSet rows = RowSetProvider.newFactory().createCachedRowSet();
        rows.setMetaData(meta);
        rows.setTableName("ITEMS");
        for (int id = 1; id <= 4; id++) {
            rows.moveToInsertRow();
            rows.updateInt(1, id);
            rows.updateInt(2, 0);
            rows.updateString(3, "original");
            rows.insertRow();
            rows.moveToCurrentRow();
        }
        rows.acceptChanges(db);
        check(calls.reusedSql == 3 && calls.prepares == 4 && calls.writes == 4 && calls.closes == 4);
        check(rows.next());
        rows.updateString(3, "first");
        rows.updateRow();
        check(rows.next());
        rows.updateString(3, "discarded");
        rows.updateRow();
        rows.refreshRow();
        rows.updateRow();
        check(!rows.rowUpdated() && !rows.columnUpdated(3));
        check("original".equals(rows.getString(3)));
        rows.deleteRow();
        rows.setShowDeleted(true);
        rows.undoDelete();
        rows.setShowDeleted(false);
        check(!rows.rowDeleted() && rows.next());
        rows.updateString(3, "third");
        rows.updateRow();
        check(rows.next());
        rows.deleteRow();

        // Row 2 was restored and must issue no SQL. Row 3 matched.
        SyncResolver r = conflicts(rows, db, calls, 0, 1, 0);
        check(!r.previousConflict() && r.getRow() == 0 && r.getStatus() == SyncResolver.NO_ROW_CONFLICT);
        check(r.nextConflict() && r.getRow() == 1 && r.getStatus() == SyncResolver.UPDATE_ROW_CONFLICT);
        // A ResultSet operation cannot move the resolver's conflict cursor.
        try { r.next(); throw new AssertionError("ordinary next"); }
        catch (UnsupportedOperationException expected) {}
        try { r.getObject(1); throw new AssertionError("ordinary getObject"); }
        catch (UnsupportedOperationException expected) {}
        check(r.getRow() == 1 && r.getStatus() == SyncResolver.UPDATE_ROW_CONFLICT);
        check(r.nextConflict() && r.getRow() == 4 && r.getStatus() == SyncResolver.DELETE_ROW_CONFLICT);
        check(!r.nextConflict() && !r.nextConflict() && r.getRow() == 0);
        check(r.getStatus() == SyncResolver.NO_ROW_CONFLICT);
        check(r.previousConflict() && r.getRow() == 4);
        check(r.previousConflict() && r.getRow() == 1);
        check(!r.previousConflict() && !r.previousConflict());

        // Ambiguous counts and driver exceptions stop the batch immediately.
        // Earlier row conflicts survive. A transport error is not a conflict.
        for (int failure : new int[]{2, -1, -2}) {
            SyncResolver mixed = conflicts(rows, db, calls, 0, failure);
            check(mixed.nextConflict() && mixed.getRow() == 1);
            if (failure != -2) check(mixed.nextConflict() && mixed.getRow() == 3);
            check(!mixed.nextConflict());
        }
        int writes = calls.writes;
        rows.acceptChanges(db);
        check(calls.writes == writes + 3 && calls.commits == 2 && rows.size() == 3);
        check(r.nextConflict() && r.getRow() == 1 && r.nextConflict() && r.getRow() == 4);
    }

    public static void main(String[] args) throws Exception {
        RowSetWriterProbe calls = new RowSetWriterProbe();
        Connection db = (Connection)Drivers.create(Connection.class, calls);
        CachedRowSet rows = RowSetProvider.newFactory().createCachedRowSet();
        RowSetMetaDataImpl meta = new RowSetMetaDataImpl();
        meta.setColumnCount(3);
        for (int i=1; i<=3; i++) {
            meta.setColumnName(i, i == 1 ? "A" : i == 2 ? "B" : "LABEL");
            meta.setColumnType(i, i == 3 ? Types.VARCHAR : Types.INTEGER);
        }
        reservedNames();
        conflictValues(meta);
        borrowedConnection(meta);
        multipleConflicts(meta);
        rows.setMetaData(meta);
        rows.setKeyColumns(new int[]{1,2});
        rows.setTableName("ITEMS");
        rows.moveToInsertRow();
        rows.updateInt(1,1);
        rows.updateInt(2,3);
        rows.updateNull(3);
        rows.insertRow();
        rows.moveToCurrentRow();
        calls.fail = true;
        conflict(rows,db,SyncResolver.INSERT_ROW_CONFLICT);
        check(calls.autoCommit && calls.rollbacks == 1 && calls.commits == 0);
        rows.beforeFirst();
        check(rows.next() && rows.rowInserted());
        calls.fail = false;
        rows.acceptChanges(db);
        check(calls.sql.equals("INSERT INTO ITEMS (A, B, LABEL) VALUES (?, ?, ?)"));
        check(calls.parameters.equals(Arrays.asList(1,3,null)));
        check(rows.next() && !rows.rowInserted());
        rows.updateString(3,"O'Brien");
        rows.updateRow();
        calls.count = 0;
        conflict(rows,db,SyncResolver.UPDATE_ROW_CONFLICT);
        check(calls.sql.equals("UPDATE ITEMS SET LABEL = ? WHERE A = ? AND B = ? AND LABEL IS NULL"));
        check(calls.parameters.equals(Arrays.asList("O'Brien",1,3)));
        check(rows.rowUpdated() && calls.rollbacks == 2);
        calls.count = 2;
        conflict(rows,db,SyncResolver.UPDATE_ROW_CONFLICT);
        check(rows.rowUpdated() && calls.rollbacks == 3);
        calls.count = 1;
        rows.acceptChanges(db);
        check(rows.next() && !rows.rowUpdated());
        rows.deleteRow();
        calls.count = 0;
        conflict(rows,db,SyncResolver.DELETE_ROW_CONFLICT);
        calls.count = 1;
        rows.acceptChanges(db);
        check(calls.sql.equals("DELETE FROM ITEMS WHERE A = ? AND B = ? AND LABEL = ?"));
        check(calls.parameters.equals(Arrays.asList(1,3,"O'Brien")));
        check(rows.size() == 0 && calls.commits == 3 && calls.autoCommit);
        check(calls.writes == 7 && calls.closes == 7);
        check(calls.metadataCalls == calls.keywordCalls && calls.quoteCalls == 0);
        meta.setSchemaName(1, " sales ");
        meta.setCatalogName(1, " retail ");
        rows.moveToInsertRow();
        rows.updateInt(1, 4);
        rows.updateInt(2, 5);
        rows.updateString(3, "new");
        rows.insertRow();
        rows.moveToCurrentRow();
        rows.acceptChanges(db);
        check(calls.sql.equals("INSERT INTO retail.sales.ITEMS (A, B, LABEL) VALUES (?, ?, ?)"));
        check(rows.next());
        rows.deleteRow();
        int writes = calls.writes;
        calls.prefix = false;
        calls.separator = " ; ";
        try { rows.acceptChanges(db); throw new AssertionError("invalid catalog separator"); }
        catch (SyncProviderException expected) { check(calls.writes == writes); }
        calls.separator = ":";
        meta.setSchemaName(1, "bad.schema");
        try { rows.acceptChanges(db); throw new AssertionError("invalid schema"); }
        catch (SyncProviderException expected) { check(calls.writes == writes); }
        meta.setSchemaName(1, "sales");
        rows.acceptChanges(db);
        check(calls.sql.equals("DELETE FROM sales.ITEMS:retail WHERE A = ? AND B = ? AND LABEL = ?"));
        check(rows.size() == 0 && calls.autoCommit);
        // Exercise the same names in each statement, including the WHERE clause.
        meta.setSchemaName(1, "販売");
        meta.setCatalogName(1, "");
        meta.setColumnName(2, "line-no");
        meta.setColumnName(3, "表示 名");
        rows.setTableName("Order Items");
        rows.moveToInsertRow();
        rows.updateInt(1, 7);
        rows.updateInt(2, 8);
        rows.updateString(3, "old");
        rows.insertRow();
        rows.moveToCurrentRow();
        int prepares = calls.prepares;
        for (String quote : new String[]{null, " ", "x", "\"\""}) {
            calls.quote = quote;
            try { rows.acceptChanges(db); throw new AssertionError("invalid quote"); }
            catch (SyncProviderException expected) {
                check(calls.prepares == prepares && calls.autoCommit);
            }
        }
        calls.quote = "\"";
        for (String column : new String[]{"bad.name", "a\"b", "a`b", "a;b", "a\nb", ""}) {
            meta.setColumnName(3, column);
            try { rows.acceptChanges(db); throw new AssertionError(column); }
            catch (SyncProviderException expected) { check(calls.prepares == prepares); }
        }
        meta.setColumnName(3, "表示 名");
        int lookups = calls.metadataCalls, quotes = calls.quoteCalls;
        rows.acceptChanges(db);
        check(calls.metadataCalls == lookups+1 && calls.quoteCalls == quotes+1);
        String table = "\"販売\".\"Order Items\"";
        check(calls.sql.equals("INSERT INTO "+table+" (A, \"line-no\", \"表示 名\") VALUES (?, ?, ?)"));
        check(calls.parameters.equals(Arrays.asList(7,8,"old")));
        System.out.println(calls.sql);
        check(rows.next());
        rows.updateString(3, "new");
        rows.updateRow();
        rows.acceptChanges(db);
        String where = " WHERE A = ? AND \"line-no\" = ? AND \"表示 名\" = ?";
        check(calls.sql.equals("UPDATE "+table+" SET \"表示 名\" = ?"+where));
        check(calls.parameters.equals(Arrays.asList("new",7,8,"old")));
        System.out.println(calls.sql);
        check(rows.next());
        rows.deleteRow();
        rows.acceptChanges(db);
        check(calls.sql.equals("DELETE FROM "+table+where));
        check(calls.parameters.equals(Arrays.asList(7,8,"new")));
        System.out.println(calls.sql);
        calls.quote = "`";
        meta.setCatalogName(1, "shop-db");
        rows.moveToInsertRow();
        rows.updateInt(1, 9);
        rows.updateInt(2, 10);
        rows.updateNull(3);
        rows.insertRow();
        rows.moveToCurrentRow();
        lookups = calls.metadataCalls;
        rows.acceptChanges(db);
        check(calls.metadataCalls == lookups+1);
        check(calls.sql.equals("INSERT INTO `販売`.`Order Items`:`shop-db` (A, `line-no`, `表示 名`) VALUES (?, ?, ?)"));
        check(rows.next());
        rows.deleteRow();
        calls.executionError = new SQLIntegrityConstraintViolationException("referenced");
        conflict(rows, db, SyncResolver.DELETE_ROW_CONFLICT);
        calls.executionError = new SQLIntegrityConstraintViolationException("foreign key", "HY000");
        conflict(rows, db, SyncResolver.DELETE_ROW_CONFLICT);
        calls.executionError = new SQLException("unavailable", "08006");
        calls.rollbackFails = true;
        try { rows.acceptChanges(db); throw new AssertionError("connection failure"); }
        catch (SyncProviderException expected) {
            check(!expected.getSyncResolver().nextConflict());
            check(!calls.autoCommit);
        }
        calls.rollbackFails = false;
        db.rollback();
        calls.executionError = null;
        rows.acceptChanges(db);
        check(rows.size() == 0 && !calls.autoCommit);
        System.out.println("PASS RowSetWriterProbe");
    }
}
