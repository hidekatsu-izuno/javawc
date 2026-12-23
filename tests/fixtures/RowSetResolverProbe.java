import javax.sql.rowset.spi.SyncProviderException;
import javax.sql.rowset.spi.SyncResolver;

public class RowSetResolverProbe {
    public static void main(String[] args) throws Exception {
        SyncProviderException error = new SyncProviderException();
        SyncResolver r = error.getSyncResolver();
        System.out.println("same resolver " + (r == error.getSyncResolver()));
        try {
            System.out.println("initial " + r.getStatus());
        } catch (NullPointerException e) {
            System.out.println("initial NullPointerException");
        }
        for (int op = 0; op < 18; op++) {
            try {
                switch (op) {
                    case 0: r.next(); break;
                    case 1: r.previous(); break;
                    case 2: r.absolute(1); break;
                    case 3: r.findColumn("ID"); break;
                    case 4: r.getObject(1); break;
                    case 5: r.getObject("ID"); break;
                    case 6: r.getString(1); break;
                    case 7: r.getInt("ID"); break;
                    case 8: r.getMetaData(); break;
                    case 9: r.wasNull(); break;
                    case 10: r.updateString(1, "x"); break;
                    case 11: r.updateRow(); break;
                    case 12: r.deleteRow(); break;
                    case 13: r.moveToInsertRow(); break;
                    case 14: r.execute(); break;
                    case 15: r.getConflictValue(1); break;
                    case 16: r.getConflictValue("ID"); break;
                    case 17: r.close(); break;
                }
                System.out.println(op + " returned");
            } catch (Exception e) {
                System.out.println(op + " " + e.getClass().getName());
            }
        }
    }
}
