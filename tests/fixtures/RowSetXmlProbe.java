import java.io.*;
import java.sql.*;
import java.util.Arrays;
import javax.sql.rowset.*;

public class RowSetXmlProbe {
    static WebRowSet sample() throws Exception {
        WebRowSet rows = RowSetProvider.newFactory().createWebRowSet();
        RowSetMetaDataImpl meta = new RowSetMetaDataImpl();
        meta.setColumnCount(3);
        meta.setColumnName(1, "id");
        meta.setColumnType(1, Types.INTEGER);
        meta.setColumnName(2, "name");
        meta.setColumnLabel(2, "Title");
        meta.setColumnType(2, Types.VARCHAR);
        meta.setColumnTypeName(2, "varchar");
        meta.setColumnDisplaySize(2, 40);
        meta.setColumnName(3, "amount");
        meta.setColumnType(3, Types.BIGINT);
        meta.setSigned(3, true);
        rows.setMetaData(meta);
        int[] keys = {1, 3};
        rows.setKeyColumns(keys);
        // Neither alias may change the key columns serialized to XML.
        keys[0] = 2;
        rows.getKeyColumns()[1] = 2;
        rows.setTableName("items");
        java.util.Map<String,Class<?>> types = new java.util.LinkedHashMap<>();
        types.put("MY_TEXT", String.class);
        types.put("MY_NUMBER", Integer.class);
        rows.setTypeMap(types);
        rows.setQueryTimeout(10);
        String[] names = {"start", null, "", "日本語 & < > ' \"", "unchanged"};
        for (int i = 0; i < names.length; i++) {
            rows.afterLast();
            rows.moveToInsertRow();
            rows.updateInt(1, i);
            rows.updateString(2, names[i]);
            rows.updateLong(3, 5000000000L + i);
            rows.insertRow();
            rows.moveToCurrentRow();
        }
        rows.last();
        rows.setOriginalRow();
        rows.first();
        rows.setOriginalRow();
        rows.updateInt(1, 0);
        System.out.println("pending " + rows.columnUpdated(1) + "/" + rows.columnUpdated("name"));
        rows.updateRow();
        rows.updateString(2, "updated");
        rows.updateRow();
        rows.absolute(2);
        rows.setOriginalRow();
        rows.deleteRow();
        return rows;
    }

    static void dump(WebRowSet rows) throws Exception {
        ResultSetMetaData meta = rows.getMetaData();
        System.out.println(rows.getTypeMap().size() + "/" + rows.getTypeMap().get("MY_TEXT")
            + "/" + rows.getTypeMap().get("MY_NUMBER"));
        System.out.println(rows.size() + "/" + rows.getTableName() + "/" + rows.getQueryTimeout()
            + "/" + Arrays.toString(rows.getKeyColumns()) + "/" + rows.getShowDeleted());
        System.out.println(meta.getColumnCount() + "/" + meta.getColumnName(2) + "/"
            + meta.getColumnLabel(2) + "/" + meta.getColumnTypeName(2) + "/"
            + meta.getColumnDisplaySize(2) + "/" + meta.isSigned(3));
        rows.setShowDeleted(true);
        while (rows.next()) {
            System.out.println(rows.getObject(1).getClass().getName() + "/" + rows.getInt(1)
                + "/" + rows.getString(2) + "/" + rows.wasNull() + "/" + rows.getLong(3)
                + "/" + rows.columnUpdated(1) + "/" + rows.columnUpdated("name") + "/" + rows.columnUpdated(3)
                + "/" + rows.rowInserted() + "/" + rows.rowUpdated() + "/" + rows.rowDeleted());
        }
    }

    static void numeric(RowSetFactory factory) throws Exception {
        WebRowSet rows = factory.createWebRowSet();
        RowSetMetaDataImpl m = new RowSetMetaDataImpl();
        int[] types = {Types.BOOLEAN, Types.SMALLINT, Types.DOUBLE, Types.REAL,
            Types.DECIMAL, Types.DATE, Types.TIME, Types.TIMESTAMP};
        m.setColumnCount(types.length);
        for (int i = 1; i <= types.length; i++) {
            m.setColumnName(i, "c" + i);
            m.setColumnType(i, types[i-1]);
        }
        rows.setMetaData(m);
        rows.moveToInsertRow();
        rows.updateBoolean(1, true);
        rows.updateShort(2, (short)-35);
        rows.updateDouble(3, 2.5);
        rows.updateFloat(4, 1.5f);
        rows.updateBigDecimal(5, new java.math.BigDecimal("103.250"));
        rows.updateDate(6, new Date(123456789L));
        rows.updateTime(7, new Time(34567000L));
        rows.updateTimestamp(8, new Timestamp(3456789012L));
        rows.insertRow();
        rows.moveToCurrentRow();
        StringWriter writer = new StringWriter();
        rows.writeXml(writer);
        WebRowSet copy = factory.createWebRowSet();
        copy.readXml(new StringReader(writer.toString()));
        copy.next();
        for (int i = 1; i <= types.length; i++) {
            Object v = copy.getObject(i);
            System.out.println(v.getClass().getName() + "/" +
                (v instanceof java.util.Date ? Long.toString(((java.util.Date)v).getTime()) : v.toString()));
        }
    }

    public static void main(String[] args) throws Exception {
        RowSetFactory factory = RowSetProvider.newFactory();
        numeric(factory);
        WebRowSet rows = sample();
        StringWriter writer = new StringWriter();
        rows.writeXml(writer);
        System.out.print(writer.toString());
        System.out.println(rows.isAfterLast() + "/" + rows.getShowDeleted() + "/" + rows.getRow());
        WebRowSet copy = factory.createWebRowSet();
        copy.readXml(new StringReader(writer.toString()));
        dump(copy);
        try {
            factory.createWebRowSet().readXml(new StringReader(writer.toString()
                .replace("java.lang.String", "RowSetXmlProbe")));
            System.out.println("application class loaded");
        } catch (SQLException expected) {
            System.out.println("type unavailable");
        }
        ByteArrayOutputStream output = new ByteArrayOutputStream();
        sample().writeXml(output);
        System.out.println(writer.toString().equals(output.toString("UTF-8")));
        copy = factory.createWebRowSet();
        copy.readXml(new ByteArrayInputStream(output.toByteArray()));
        dump(copy);
        rows = sample();
        rows.beforeFirst();
        StringWriter fromCursor = new StringWriter();
        factory.createWebRowSet().writeXml(rows, fromCursor);
        System.out.println(fromCursor.toString().contains("<currentRow>"));
        rows.beforeFirst();
        output.reset();
        factory.createWebRowSet().writeXml(rows, output);
        System.out.println(output.toString("UTF-8").equals(fromCursor.toString()));
    }
}
