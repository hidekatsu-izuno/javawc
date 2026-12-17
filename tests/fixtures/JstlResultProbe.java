import jakarta.servlet.jsp.jstl.sql.Result;
import jakarta.servlet.jsp.jstl.sql.ResultSupport;
import java.sql.Types;
import java.util.Arrays;
import javax.sql.rowset.CachedRowSet;
import javax.sql.rowset.RowSetMetaDataImpl;
import javax.sql.rowset.RowSetProvider;

public class JstlResultProbe {
    private static CachedRowSet rows() throws Exception {
        RowSetMetaDataImpl meta = new RowSetMetaDataImpl();
        meta.setColumnCount(2);
        meta.setColumnName(1, "ID");
        meta.setColumnType(1, Types.INTEGER);
        meta.setColumnName(2, "Label");
        meta.setColumnType(2, Types.VARCHAR);
        CachedRowSet rows = RowSetProvider.newFactory().createCachedRowSet();
        rows.setMetaData(meta);
        for (int i = 0; i < 3; i++) {
            rows.moveToInsertRow();
            rows.updateInt(1, i);
            if (i == 1) rows.updateNull(2);
            else rows.updateString(2, "row" + i);
            rows.insertRow();
            rows.moveToCurrentRow();
        }
        rows.beforeFirst();
        return rows;
    }

    public static void main(String[] args) throws Exception {
        for (int limit : new int[] {-1, 0, 2, 3, 4}) {
            CachedRowSet input = rows();
            Result result = limit < 0 ? ResultSupport.toResult(input) : ResultSupport.toResult(input, limit);
            input.close();
            System.out.println(Arrays.toString(result.getColumnNames()));
            System.out.println(result.getRowCount() + ":" + result.isLimitedByMaxRows());
            for (int i = 0; i < result.getRowCount(); i++) {
                System.out.println(result.getRows()[i].get("id") + ":" + result.getRows()[i].get("LABEL")
                        + ":" + Arrays.toString(result.getRowsByIndex()[i]));
            }
        }
    }
}
