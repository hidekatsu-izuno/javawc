import java.sql.*;
import java.util.*;

public final class SqlDiagnosticsProbe {
    public static void main(String[] args) throws Exception {
        for (Class<?> type : new Class<?>[]{java.sql.Date.class, Time.class, Timestamp.class}) {
            System.out.println(type.getName() + ":" + type.getConstructors().length
                    + ":" + type.getConstructor(long.class).getParameterCount());
        }
        Throwable cause = new IllegalStateException("source");
        int[] counts = {7, Statement.SUCCESS_NO_INFO, Statement.EXECUTE_FAILED};
        BatchUpdateException batch = new BatchUpdateException("batch", "42000", 42, counts, cause);
        counts[0] = 99;
        batch.getUpdateCounts()[1] = 88;
        batch.getLargeUpdateCounts()[2] = 77;
        System.out.println(batch.getMessage() + ":" + batch.getSQLState() + ":" + batch.getErrorCode()
                + ":" + (batch.getCause() == cause));
        System.out.println(Arrays.toString(batch.getUpdateCounts()));
        System.out.println(Arrays.toString(batch.getLargeUpdateCounts()));
        long[] large = {2147483648L, 4294967297L, -2};
        BatchUpdateException overflow = new BatchUpdateException("wide", "23000", 1, large, cause);
        large[0] = 0;
        System.out.println(Arrays.toString(overflow.getLargeUpdateCounts()));
        System.out.println(Arrays.toString(overflow.getUpdateCounts()));
        System.out.println(new BatchUpdateException(cause).getMessage());
        BatchUpdateException empty = new BatchUpdateException((int[]) null);
        empty.initCause(cause);
        System.out.println((empty.getUpdateCounts() == null) + ":" + (empty.getLargeUpdateCounts() == null)
                + ":" + (empty.getCause() == cause));
        Map<String, ClientInfoStatus> failed = new HashMap<>();
        failed.put("name", ClientInfoStatus.REASON_VALUE_TRUNCATED);
        SQLClientInfoException info = new SQLClientInfoException("client", "HY000", 7, failed, cause);
        System.out.println((info.getFailedProperties() == failed) + ":" + info.getFailedProperties().get("name")
                + ":" + info.getSQLState() + ":" + info.getErrorCode() + ":" + (info.getCause() == cause));
        System.out.println(Arrays.toString(ClientInfoStatus.values()));
        System.out.println(Arrays.toString(PseudoColumnUsage.values()));
        System.out.println(PseudoColumnUsage.valueOf("WHERE_CLAUSE_ONLY").ordinal());
        DataTruncation read = new DataTruncation(3, false, true, 10, 4);
        DataTruncation write = new DataTruncation(-1, true, false, -1, -1, cause);
        read.setNextWarning(write);
        System.out.println(read.getMessage() + ":" + read.getSQLState() + ":" + read.getIndex()
                + ":" + read.getRead() + ":" + read.getParameter() + ":" + read.getDataSize()
                + ":" + read.getTransferSize() + ":" + read.getNextWarning().getSQLState()
                + ":" + (write.getCause() == cause));
        DriverPropertyInfo property = new DriverPropertyInfo("driver", "default");
        System.out.println(property.name + ":" + property.value + ":" + property.required
                + ":" + property.description + ":" + property.choices);
        property.required = true;
        property.choices = new String[]{"one", "two"};
        System.out.println(property.required + ":" + property.choices[1]);
        SQLPermission permission = new SQLPermission("driver.*");
        System.out.println(permission.implies(new SQLPermission("driver.load", "ignored"))
                + ":" + permission.implies(new SQLPermission("load")));
    }
}
