import java.sql.*;
import javax.sql.*;
import javax.sql.rowset.*;

public class RowSetProbe {
    static RowSetMetaDataImpl schema() throws Exception {
        RowSetMetaDataImpl m = new RowSetMetaDataImpl();
        m.setColumnCount(3);
        m.setColumnName(1, "id");
        m.setColumnType(1, Types.INTEGER);
        m.setColumnName(2, "name");
        m.setColumnType(2, Types.VARCHAR);
        m.setColumnName(3, "amount");
        m.setColumnType(3, Types.BIGINT);
        return m;
    }

    static void append(CachedRowSet r, int id, String name) throws Exception {
        r.afterLast();
        r.moveToInsertRow();
        r.updateInt(1, id);
        r.updateString("name", name);
        if (id == 1) r.updateNull(3);
        else r.updateLong(3, 9000000001L);
        r.insertRow();
        r.moveToCurrentRow();
    }

    public static void main(String[] args) throws Exception {
        RowSetFactory f = RowSetProvider.newFactory();
        System.out.println(f.createJdbcRowSet() != null);
        System.out.println(f.createWebRowSet() != null);
        System.out.println(f.createFilteredRowSet() != null);
        System.out.println(f.createJoinRowSet().supportsInnerJoin());
        try (CachedRowSet copyAfterClose = f.createCachedRowSet()) {
            try (CachedRowSet r = f.createCachedRowSet()) {
                r.setMetaData(schema());
                r.setTableName("example");
                System.out.println(r.getTableName() + " " + r.getMetaData().getColumnCount());
                append(r, 1, "first");
                append(r, 2, "second");
                System.out.println(r.size());
                r.beforeFirst();
                while (r.next()) {
                    System.out.println(r.getRow() + ":" + r.getInt("ID") + ":" + r.getString(2)
                            + ":" + r.getLong(3) + ":" + r.wasNull() + ":" + r.rowInserted());
                }
                System.out.println(r.isAfterLast());
                r.beforeFirst();
                try (CachedRowSet copy = f.createCachedRowSet()) {
                    copy.populate(r);
                    System.out.println(copy.size() + ":" + copy.isBeforeFirst());
                    while (copy.next()) {
                        System.out.println(copy.getString("name") + ":" + copy.rowInserted());
                    }
                }
                r.absolute(2);
                System.out.println(r.isLast() + ":" + r.getObject(1));
                r.setOriginalRow();
                r.updateString(2, "edited");
                r.updateRow();
                System.out.println(r.getString("name") + ":" + r.rowUpdated());
                try { r.undoUpdate(); } catch (SQLException e) { System.out.println("not inserted"); }
                System.out.println(r.getString(2) + ":" + r.rowUpdated());
                r.first();
                System.out.println(r.isFirst() + ":" + r.getString("name"));
                try { r.getInt(0); } catch (SQLException e) { System.out.println("column"); }
                try { r.findColumn("missing"); } catch (SQLException e) { System.out.println("name"); }
                r.beforeFirst();
                copyAfterClose.populate(r);
            }
            copyAfterClose.last();
            System.out.println(copyAfterClose.getString("name"));
        }
    }
}
