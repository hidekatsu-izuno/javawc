import java.lang.reflect.*;
import java.sql.*;
import java.util.*;
import javax.sql.rowset.*;
import javax.sql.rowset.spi.SyncProviderException;
import javax.sql.rowset.spi.SyncResolver;

// Check the actual JDBC calls, without needing a host database in the guest.
public class RowSetWriterProbe implements InvocationHandler {
    final List<Object> parameters = new ArrayList<>();
    String sql;
    int count = 1, commits, rollbacks, closes, writes;
    boolean autoCommit = true, fail;

    static void check(boolean ok) {
        if (!ok) throw new AssertionError();
    }
    Object proxy(Class<?> type) {
        return Proxy.newProxyInstance(RowSetWriterProbe.class.getClassLoader(), new Class<?>[]{type}, this);
    }
    public Object invoke(Object p, Method m, Object[] a) throws Throwable {
        switch (m.getName()) {
            case "getAutoCommit": return autoCommit;
            case "setAutoCommit": autoCommit = (Boolean)a[0]; return null;
            case "prepareStatement":
                check(!autoCommit);
                sql = (String)a[0];
                parameters.clear();
                return proxy(PreparedStatement.class);
            case "setObject": case "setNull":
                check((Integer)a[0] == parameters.size()+1);
                parameters.add(m.getName().equals("setNull") ? null : a[1]);
                return null;
            case "executeUpdate":
                writes++;
                if (fail) throw new SQLException("duplicate key", "23505");
                return count;
            case "commit": commits++; return null;
            case "rollback": rollbacks++; return null;
            case "close": check(!(p instanceof Connection)); closes++; return null;
            default: throw new AssertionError(m.getName());
        }
    }

    static void conflict(CachedRowSet rows, Connection db, int operation) throws Exception {
        try { rows.acceptChanges(db); throw new AssertionError("accepted"); }
        catch (SyncProviderException expected) {
            SyncResolver resolver = expected.getSyncResolver();
            check(resolver.nextConflict());
            check(resolver.getRow() == 1 && resolver.getStatus() == operation);
            check(!resolver.nextConflict());
            check(resolver.previousConflict() && resolver.getStatus() == operation);
            check(!resolver.previousConflict());
        }
    }

    public static void main(String[] args) throws Exception {
        RowSetWriterProbe calls = new RowSetWriterProbe();
        Connection db = (Connection)calls.proxy(Connection.class);
        CachedRowSet rows = RowSetProvider.newFactory().createCachedRowSet();
        RowSetMetaDataImpl meta = new RowSetMetaDataImpl();
        meta.setColumnCount(3);
        for (int i=1; i<=3; i++) {
            meta.setColumnName(i, i == 1 ? "A" : i == 2 ? "B" : "LABEL");
            meta.setColumnType(i, i == 3 ? Types.VARCHAR : Types.INTEGER);
        }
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
        System.out.println("PASS RowSetWriterProbe");
    }
}
