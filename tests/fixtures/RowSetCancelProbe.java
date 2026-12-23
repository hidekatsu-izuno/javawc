import java.sql.SQLException;
import java.sql.Types;
import javax.sql.RowSetEvent;
import javax.sql.RowSetListener;
import javax.sql.rowset.CachedRowSet;
import javax.sql.rowset.RowSetMetaDataImpl;
import javax.sql.rowset.RowSetProvider;

public class RowSetCancelProbe implements RowSetListener {
    private int changes;

    public void cursorMoved(RowSetEvent e) {}
    public void rowSetChanged(RowSetEvent e) {}
    public void rowChanged(RowSetEvent e) { changes++; }

    private void show(CachedRowSet r, String step) throws SQLException {
        System.out.println(step + ":" + r.getInt(1) + ":" + r.columnUpdated(1)
                + ":" + r.rowUpdated() + ":" + r.rowDeleted() + ":" + changes);
    }

    private static void invalid(CachedRowSet r, int op) throws SQLException {
        try {
            switch (op) {
                case 0: r.cancelRowUpdates(); break;
                case 1: r.refreshRow(); break;
                case 2: r.updateRow(); break;
                case 3: r.deleteRow(); break;
                case 4: r.undoDelete(); break;
                case 5: r.setOriginalRow(); break;
                default: r.undoInsert();
            }
            throw new AssertionError(op);
        } catch (SQLException expected) {
            System.out.println("invalid:" + op);
        } catch (ClassCastException jdkInsertRow) {
            if (op != 3) throw jdkInsertRow;
            System.out.println("invalid:3:ClassCastException");
        }
    }

    public static void main(String[] args) throws SQLException {
        CachedRowSet r = RowSetProvider.newFactory().createCachedRowSet();
        RowSetMetaDataImpl m = new RowSetMetaDataImpl();
        m.setColumnCount(1);
        m.setColumnName(1, "id");
        m.setColumnType(1, Types.INTEGER);
        r.setMetaData(m);
        r.moveToInsertRow();
        r.updateInt(1, 10);
        r.insertRow();
        r.moveToCurrentRow();
        r.beforeFirst();
        invalid(r, 0);
        invalid(r, 1);
        r.undoDelete();
        r.first();
        RowSetCancelProbe events = new RowSetCancelProbe();
        r.addRowSetListener(events);
        r.setOriginalRow();
        if (args.length > 0 && args[0].equals("timing")) {
            r.updateInt(1, 20);
            r.cancelRowUpdates();
            events.show(r, "before-updateRow");
            r.updateInt(1, 30);
            r.updateRow();
            r.cancelRowUpdates();
            events.show(r, "after-updateRow");
            r.close();
            return;
        }
        r.updateRow();
        events.show(r, "unchanged");
        r.updateInt(1, 20);
        r.moveToCurrentRow();
        events.show(r, "pending");
        r.refreshRow();
        events.show(r, "refresh");
        r.updateInt(1, 30);
        r.updateRow();
        r.updateRow();
        events.show(r, "updated");
        r.updateInt(1, 40);
        r.refreshRow();
        events.show(r, "restored");
        r.deleteRow();
        r.undoDelete();
        r.setShowDeleted(true);
        events.show(r, "hidden");
        r.undoDelete();
        r.undoDelete();
        events.show(r, "visible");
        r.moveToInsertRow();
        r.updateInt(1, 50);
        for (int op = 0; op < 7; op++) invalid(r, op);
        r.moveToCurrentRow();
        events.show(r, "preserved");
        r.afterLast();
        invalid(r, 0);
        invalid(r, 1);
        r.close();
    }
}
