import java.lang.reflect.*;
import java.sql.*;
import java.util.Arrays;
import javax.sql.RowSetInternal;
import javax.sql.rowset.*;

public class RowSetConnectionProbe implements InvocationHandler, Driver {
    public boolean acceptsURL(String url) { return "jdbc:rows:test".equals(url); }
    public Connection connect(String url, java.util.Properties info) {
        return acceptsURL(url) ? (Connection) proxy(Connection.class) : null;
    }
    public int getMajorVersion() { return 1; }
    public int getMinorVersion() { return 0; }
    public boolean jdbcCompliant() { return false; }
    public java.util.logging.Logger getParentLogger() { return null; }
    public DriverPropertyInfo[] getPropertyInfo(String url, java.util.Properties info) {
        return new DriverPropertyInfo[0];
    }

    // Exercise an archive static in both directions across a JDBC callback.
    private static RowSetFactory factory;
    private static Object fromCallback;
    int closes;
    boolean fail;
    Object proxy(Class<?> type) {
        return Proxy.newProxyInstance(RowSetConnectionProbe.class.getClassLoader(),new Class<?>[]{type},this);
    }
    public Object invoke(Object proxy, Method method, Object[] args) throws Throwable {
        String name=method.getName();
        if (name.equals("prepareStatement")) {
            System.out.println("prepare " + Arrays.toString(args));
            return proxy(PreparedStatement.class);
        }
        if (name.equals("getMetaData")) return proxy(DatabaseMetaData.class);
        if (name.equals("locatorsUpdateCopy")) return false;
        if (name.equals("getAutoCommit")) return true;
        if (name.equals("executeUpdate")) { System.out.println(name); return 1; }
        if (name.equals("executeQuery")) {
            System.out.println(name);
            if (fail) throw new SQLException("query failed");
            System.out.println(factory.getClass().getName());
            CachedRowSet r=factory.createCachedRowSet();
            System.out.println("empty slot=" + (fromCallback == null));
            fromCallback = new java.util.ArrayDeque<String>();
            RowSetMetaDataImpl m=new RowSetMetaDataImpl();
            m.setColumnCount(2);
            m.setColumnName(1,"id");
            m.setColumnType(1,Types.INTEGER);
            m.setColumnName(2,"name");
            m.setColumnType(2,Types.VARCHAR);
            r.setMetaData(m);
            r.moveToInsertRow();
            r.updateInt(1,42);
            r.updateString(2,"answer");
            r.insertRow();
            r.moveToCurrentRow();
            r.beforeFirst();
            return r;
        }
        if(name.equals("close")){
            if(proxy instanceof Connection) closes++;
            else System.out.println("close statement");
            return null;
        }
        System.out.println(name + " " + Arrays.toString(args));
        return null;
    }

    public static void main(String[] args) throws Exception {
        factory=RowSetProvider.newFactory();
        RowSetConnectionProbe driver=new RowSetConnectionProbe();
        Connection con=(Connection)driver.proxy(Connection.class);
        CachedRowSet rows=factory.createCachedRowSet();
        rows.setCommand("SELECT id, name FROM items WHERE id = ? AND name = ? AND a = ? AND b = ? AND c = ?");
        rows.setInt(1,42);
        rows.setString(2,"answer");
        rows.setNull(3,Types.INTEGER);
        rows.setObject(4,"test",Types.VARCHAR);
        rows.setObject(5,7,Types.INTEGER,0);
        rows.setMaxRows(9);
        rows.setMaxFieldSize(50);
        rows.setQueryTimeout(3);
        rows.setEscapeProcessing(false);
        System.out.println(Arrays.toString(RowIdLifetime.values()));
        rows.execute(con);
        System.out.println(fromCallback.getClass().getName());
        System.out.println("borrowed=" + (((RowSetInternal)rows).getConnection()==con));
        System.out.println(rows.size()+":"+rows.next()+":"+rows.getInt("id")+":"+rows.getString(2)+":"+rows.rowInserted());
        rows.commit();
        rows.rollback();
        // No statement can run on the insert row, but the explicit argument
        // still replaces (or clears) the connection visible to RowSetInternal.
        rows.moveToInsertRow();
        Connection other = (Connection)driver.proxy(Connection.class);
        for (Connection supplied : new Connection[]{other, null, con}) {
            try {
                rows.acceptChanges(supplied);
                throw new AssertionError("accepted insert row");
            } catch (javax.sql.rowset.spi.SyncProviderException expected) {
                if (((RowSetInternal)rows).getConnection() != supplied)
                    throw new AssertionError("stale connection");
            }
        }
        rows.moveToCurrentRow();
        CachedRowSet change=factory.createCachedRowSet();
        change.setCommand("UPDATE items SET id = ?");
        change.setInt(1,10);
        change.execute(con);
        System.out.println("closed=" + driver.closes);
        DriverManager.registerDriver(driver);
        try (JdbcRowSet live = factory.createJdbcRowSet()) {
            live.setUrl("jdbc:rows:test");
            live.setCommand("SELECT id, name FROM items WHERE id = ?");
            live.setInt(1, 42);
            live.setMaxRows(4);
            live.execute();
            System.out.println("live=" + live.next() + "/" + live.getString("name"));
            live.beforeFirst();
            JoinRowSet join = factory.createJoinRowSet();
            join.addRowSet(rows, 1);
            try {
                join.addRowSet(live, 1);
            } catch (ClassCastException expected) {
                System.out.println("explicit key rejected");
            }
            live.setMatchColumn(1);
            join.addRowSet(live);
            System.out.println("joined=" + join.size() + "/" + join.next() + "/" + join.getInt(1)
                + "/" + join.getString(2) + "/" + join.getString(3));
            System.out.println("consumed=" + live.isAfterLast() + "/" + live.getAutoCommit());
            for (Object source : join.getRowSets()) System.out.println("cached=" + (source instanceof CachedRowSet));
        } finally {
            DriverManager.deregisterDriver(driver);
        }
        System.out.println("closed=" + driver.closes);
    }
}
