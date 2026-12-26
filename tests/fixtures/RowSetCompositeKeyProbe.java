import java.sql.*;
import javax.sql.rowset.*;
import javax.sql.rowset.spi.SyncProviderException;
import javax.sql.rowset.spi.SyncResolver;

// Reference-only probe for the OpenJDK provider with a real composite key.
public class RowSetCompositeKeyProbe {
    static void inspect(SyncResolver resolver) throws SQLException {
        while (resolver.nextConflict()) {
            System.out.println("row " + resolver.getRow() + " status " + resolver.getStatus());
            for (int column = 1; column <= 2; column++) {
                try {
                    System.out.println("column " + column + " " + resolver.getConflictValue(column));
                } catch (SQLException failure) {
                    System.out.println("column " + column + " " + failure.getClass().getName());
                }
                String name = column == 1 ? "A" : "B";
                try {
                    System.out.println(name + " " + resolver.getConflictValue(name));
                } catch (SQLException failure) {
                    System.out.println(name + " " + failure.getClass().getName());
                }
            }
            try {
                resolver.setResolvedValue(1, 1);
                System.out.println("resolved");
            } catch (SQLException failure) {
                System.out.println("resolution " + failure.getClass().getName());
            }
        }
    }
    static void insert(Connection db, int a, int b) throws Exception {
        try (CachedRowSet rows = RowSetProvider.newFactory().createCachedRowSet()) {
            rows.setCommand("SELECT A, B FROM ITEMS");
            rows.execute(db);
            rows.setTableName("ITEMS");
            rows.setKeyColumns(new int[]{1, 2});
            rows.moveToInsertRow();
            rows.updateInt(1, a);
            rows.updateInt(2, b);
            rows.insertRow();
            rows.moveToCurrentRow();
            try {
                rows.acceptChanges(db);
                System.out.println(a + "," + b + " accepted");
            } catch (SyncProviderException ex) {
                System.out.println(a + "," + b + " conflict");
                inspect(ex.getSyncResolver());
            }
        }
    }
    public static void main(String[] args) throws Exception {
        try (Connection db = DriverManager.getConnection(args.length == 0 ? "jdbc:h2:mem:keys" : args[0], "SA", "");
             Statement st = db.createStatement()) {
            st.execute("CREATE TABLE ITEMS (A INT, B INT, PRIMARY KEY (A,B))");
            st.executeUpdate("INSERT INTO ITEMS VALUES (1,2)");
            db.setAutoCommit(false);
            insert(db, 1, 2);
            insert(db, 1, 3);
            insert(db, 4, 2);
            insert(db, 4, 3);
            st.executeUpdate("DELETE FROM ITEMS WHERE A<>1 OR B<>2");
            System.out.println("direct insert " + st.executeUpdate("INSERT INTO ITEMS VALUES (1,3),(4,2),(4,3)"));
            db.rollback();
        }
    }
}
