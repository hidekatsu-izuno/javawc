import java.sql.JDBCType;
import java.sql.ResultSetMetaData;
import java.sql.SQLException;
import java.sql.SQLType;
import java.sql.Types;
import javax.sql.RowSetEvent;
import javax.sql.RowSetMetaData;
import javax.sql.rowset.RowSetMetaDataImpl;
import javax.sql.rowset.RowSetWarning;

public class RowMetaProbe {
    public static void main(String[] args) throws Exception {
        RowSetMetaDataImpl d = new RowSetMetaDataImpl();
        RowSetMetaData columns = d;
        ResultSetMetaData info = d;
        System.out.println(columns.getColumnCount());
        columns.setColumnCount(3);
        System.out.println("[" + info.getColumnLabel(1) + "," + info.getColumnName(1)
            + "," + info.getSchemaName(1) + "," + info.getTableName(1)
            + "," + info.getCatalogName(1) + "," + info.getColumnTypeName(1) + "]");
        columns.setColumnType(1, Types.DECIMAL);
        columns.setColumnName(1, "amount");
        columns.setColumnLabel(1, "Total");
        columns.setColumnTypeName(1, "DECIMAL");
        columns.setTableName(1, "invoice");
        columns.setSchemaName(1, "accounting");
        columns.setCatalogName(1, "primary");
        columns.setNullable(1, ResultSetMetaData.columnNullableUnknown);
        columns.setPrecision(1, 8);
        columns.setScale(1, 2);
        columns.setColumnDisplaySize(1, 10);
        columns.setCurrency(1, true);
        columns.setSigned(1, true);
        columns.setAutoIncrement(2, true);
        columns.setCaseSensitive(2, true);
        columns.setSearchable(2, true);
        columns.setColumnName(2, null);
        for (int i = 1; i <= 3; i++) {
            System.out.println(info.getColumnName(i) + "/" + info.getColumnLabel(i) + "/" + info.getColumnTypeName(i));
            System.out.println(info.getTableName(i) + "/" + info.getSchemaName(i) + "/" + info.getCatalogName(i));
            System.out.println(info.getPrecision(i) + " " + info.getScale(i) + " " + info.getColumnDisplaySize(i) + " " + info.isNullable(i));
            System.out.println(info.isCurrency(i) + " " + info.isSigned(i) + " " + info.isAutoIncrement(i) + " " + info.isSearchable(i) + " " + info.isCaseSensitive(i));
            System.out.println(info.isReadOnly(i) + " " + info.isWritable(i) + " " + info.isDefinitelyWritable(i));
        }
        for (SQLType t : JDBCType.values()) {
            int code = t.getVendorTypeNumber();
            columns.setColumnType(3, code);
            System.out.println(t.getVendor() + " " + t.getName() + " " + code + " " + info.getColumnClassName(3)
                + " " + (JDBCType.valueOf(code) == t) + " " + (JDBCType.valueOf(t.getName()) == t));
        }
        System.out.println(d.isWrapperFor(RowSetMetaData.class) + " " + (d.unwrap(ResultSetMetaData.class) == d));
        try { d.unwrap(String.class); } catch (SQLException e) { System.out.println(e.getMessage()); }
        try { columns.setColumnCount(0); } catch (SQLException e) { System.out.println(e.getMessage()); }
        try { columns.setScale(1, -1); } catch (SQLException e) { System.out.println(e.getMessage()); }
        try { columns.setColumnType(0, 9001); } catch (SQLException e) { System.out.println(e.getMessage()); }
        try { columns.setNullable(1, -1); } catch (SQLException e) { System.out.println(e.getMessage()); }
        try { info.getPrecision(4); } catch (SQLException e) { System.out.println(e.getMessage()); }
        try { JDBCType.valueOf(-300); } catch (IllegalArgumentException e) { System.out.println(e.getMessage()); }
        columns.setColumnCount(1);
        System.out.println(d.getColumnName(1) + " " + d.getColumnType(1));
        RowSetWarning warning = new RowSetWarning("first", "ABCDE", 23);
        RowSetWarning next = new RowSetWarning("second");
        warning.setNextWarning(next);
        System.out.println(warning.getSQLState() + " " + warning.getErrorCode() + " " + warning.getNextWarning().getMessage());
        next.setNextException(new SQLException());
        try { next.getNextWarning(); } catch (Error e) { System.out.println("bad chain"); }
        try { new RowSetEvent(null); } catch (IllegalArgumentException e) { System.out.println("bad source"); }
    }
}
