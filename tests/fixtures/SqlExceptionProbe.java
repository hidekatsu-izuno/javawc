import java.sql.SQLException;
import java.sql.SQLDataException;
import java.sql.SQLNonTransientException;
import java.sql.SQLRecoverableException;
import java.sql.SQLTimeoutException;
import java.sql.SQLTransientException;
import java.sql.SQLWarning;
import java.util.Iterator;

public final class SqlExceptionProbe {
    private static final class ApplicationFailure extends SQLDataException {
        ApplicationFailure(Throwable cause) {
            super("data", "22000", 701, cause);
        }
    }

    private static void show(SQLException failure) {
        System.out.println(failure.getClass().getSimpleName() + " " + failure.getMessage()
                + " " + failure.getSQLState() + " " + failure.getErrorCode() + " " + failure.getCause());
    }

    public static void main(String[] args) throws Exception {
        IllegalArgumentException original = new IllegalArgumentException("initial");
        show(new SQLException());
        show(new SQLException("reason"));
        show(new SQLException("reason", "22001"));
        show(new SQLException("reason", "22002", 402));
        show(new SQLException(original));
        show(new SQLException("reason", original));
        show(new SQLException("reason", "22003", original));
        show(new SQLException("reason", "22004", 404, original));
        show(new SQLRecoverableException(original));

        SQLException first = new ApplicationFailure(original);
        SQLException last = new SQLTimeoutException("timeout", "HYT00", 30, new Exception("deadline"));
        first.setNextException(last);
        first.setNextException(null);
        first.setNextException(new SQLException("last"));
        show(first);
        show(last);
        System.out.println(first instanceof SQLNonTransientException);
        System.out.println(last instanceof SQLTransientException);
        System.out.println(first.getNextException() == last);

        Iterator<Throwable> chain = first.iterator();
        while (chain.hasNext()) {
            System.out.println(chain.next());
        }
        try {
            chain.next();
        } catch (RuntimeException exhausted) {
            System.out.println(exhausted.getClass().getSimpleName());
        }
        try {
            chain.remove();
        } catch (RuntimeException unsupported) {
            System.out.println(unsupported.getClass().getSimpleName());
        }

        SQLWarning warning = new SQLWarning("warning", "01000", 10);
        SQLWarning following = new SQLWarning("following", "01001");
        warning.setNextWarning(following);
        System.out.println(warning.getNextWarning() == following);
        following.setNextException(new SQLException("unexpected type"));
        try {
            following.getNextWarning();
        } catch (Error invalid) {
            System.out.println(invalid.getMessage());
        }

        System.out.println(SQLException.class.getDeclaredField("next").getType().getName());
        System.out.println(SQLTimeoutException.class.getConstructor(Throwable.class).newInstance(original).getCause() == original);
    }
}
