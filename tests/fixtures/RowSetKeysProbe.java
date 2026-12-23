import java.sql.SQLException;
import java.util.Arrays;
import javax.sql.rowset.*;

public class RowSetKeysProbe {
    private static void set(CachedRowSet rows, int... keys) throws SQLException {
        String result = "ok";
        try {
            rows.setKeyColumns(keys);
        } catch (Exception error) {
            result = error.getClass().getName();
        }
        System.out.println(Arrays.toString(keys) + " " + result + " " + Arrays.toString(rows.getKeyColumns()));
    }

    public static void main(String[] args) throws Exception {
        CachedRowSet rows = RowSetProvider.newFactory().createCachedRowSet();
        System.out.println("initial " + Arrays.toString(rows.getKeyColumns()));
        set(rows, 5, 1);
        set(rows, 0, -1);
        RowSetMetaDataImpl meta = new RowSetMetaDataImpl();
        meta.setColumnCount(3);
        rows.setMetaData(meta);
        int[] keys = {3, 1};
        set(rows, keys);
        keys[0] = 2;
        System.out.println("input " + Arrays.toString(rows.getKeyColumns()));
        int[] output = rows.getKeyColumns();
        output[1] = 2;
        System.out.println("output " + Arrays.toString(rows.getKeyColumns()));
        if (args.length != 0) {
            // Reproduce the OpenJDK setter's partially initialized state.
            set(rows, 1, 4);
            set(rows, 0);
            set(rows, -1);
        }
        set(rows, 2, 2);
        set(rows, 1, 2, 3, 1);
        set(rows);
        set(rows, (int[]) null);
        set(rows, 3);
        rows.setTableName("ITEMS");
        try {
            rows.setTableName(null);
            throw new AssertionError("null table name");
        } catch (SQLException expected) {
            System.out.println("table " + rows.getTableName());
        }
        rows.setPageSize(10);
        rows.setMaxRows(10);
        for (int size : new int[]{10, 11, -1, 0}) {
            try {
                rows.setPageSize(size);
                System.out.println("page " + rows.getPageSize());
            } catch (SQLException expected) {
                System.out.println("invalid " + size + " retained " + rows.getPageSize());
            }
        }
    }
}
