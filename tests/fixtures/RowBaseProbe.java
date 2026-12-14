import java.io.ByteArrayInputStream;
import java.sql.ResultSet;
import java.sql.SQLException;
import java.sql.SQLFeatureNotSupportedException;
import java.sql.Types;
import java.util.Enumeration;
import javax.sql.rowset.BaseRowSet;
import javax.sql.rowset.spi.SyncFactory;
import javax.sql.rowset.spi.SyncProvider;
import javax.sql.rowset.spi.SyncProviderException;

public class RowBaseProbe extends BaseRowSet {
    public static void main(String[] args) throws Exception {
        RowBaseProbe rows = new RowBaseProbe();
        System.out.println(rows.getType() + " " + rows.getConcurrency() + " " + rows.getTransactionIsolation());
        System.out.println(rows.getFetchDirection() + " " + rows.isReadOnly() + " " + rows.getShowDeleted());
        System.out.println(rows.getEscapeProcessing() + " " + rows.getFetchSize() + " " + rows.getMaxRows());
        rows.setUrl("jdbc:example");
        System.out.println(rows.getUrl() + " " + rows.getDataSourceName());
        rows.setDataSourceName("db");
        System.out.println(rows.getUrl() + " " + rows.getDataSourceName());
        rows.setMaxRows(5);
        rows.setFetchSize(2);
        try { rows.setMaxRows(1); } catch (SQLException e) { System.out.println("max"); }
        rows.setType(ResultSet.TYPE_FORWARD_ONLY);
        try { rows.setFetchDirection(ResultSet.FETCH_REVERSE); } catch (SQLException e) { System.out.println("forward"); }
        try { rows.notifyCursorMoved(); } catch (SQLException e) { System.out.println("not a RowSet"); }
        rows.initParams();
        rows.setCommand("query");
        rows.setString(2, "param");
        try { rows.getParams(); } catch (SQLException e) { System.out.println("gap"); }
        rows.setInt(1, 42);
        rows.setNull(3, Types.INTEGER);
        rows.setObject(4, "value", Types.CHAR, 2);
        ByteArrayInputStream stream = new ByteArrayInputStream(new byte[]{1,2});
        rows.setBinaryStream(5, stream, 2);
        Object[] params = rows.getParams();
        System.out.println(rows.getCommand() + " " + params.length + " " + params[0] + " " + params[1]);
        for (int i=2; i<params.length; ++i) {
            for (Object part : (Object[]) params[i]) System.out.println(part == stream ? "input" : part);
        }
        rows.clearParameters();
        System.out.println(rows.getParams().length);
        try { rows.setInt("unsupported", 1); } catch (SQLFeatureNotSupportedException e) { System.out.println("named"); }
        System.out.println(SyncFactory.getSyncFactory() == SyncFactory.getSyncFactory());
        Enumeration<SyncProvider> all = SyncFactory.getRegisteredProviders();
        int count = 0;
        while (all.hasMoreElements()) {
            SyncProvider p = all.nextElement();
            if (p.getProviderID() != null) count++;
        }
        System.out.println(count);
        SyncProvider p = SyncFactory.getInstance("missing");
        System.out.println(p.getProviderID() + " " + p.getProviderGrade() + " " + p.getDataSourceLock());
        System.out.println(p.supportsUpdatableView() + " " + (p.getRowSetReader()!=null) + " " + (p.getRowSetWriter()!=null));
        try { p.setDataSourceLock(SyncProvider.DATASOURCE_DB_LOCK); }
        catch (SyncProviderException e) { System.out.println("unsupported lock"); }
    }
}
