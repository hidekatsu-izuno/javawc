import java.io.*;
import java.sql.*;
import java.util.*;

public class RowSetJdbcHost {
    private final Connection db;
    private final Statement peer;
    private PreparedStatement ps;
    private int commits, rollbacks, writes;
    private boolean done;
    private Savepoint point;

    RowSetJdbcHost(Connection db, Statement peer) {
        this.db = db;
        this.peer = peer;
    }

    void verify(int committed, int rolledBack, int executions, String... labels) throws SQLException {
        if (ps != null || !db.getAutoCommit() || commits != committed
                || rollbacks != rolledBack || writes != executions)
            throw new AssertionError("transaction: " + commits + "/" + rollbacks + "/" + writes);
        try (ResultSet rs = peer.executeQuery("SELECT A, B, \"item label\" FROM ITEMS ORDER BY B")) {
            for (int i = 0; i < labels.length; i++)
                if (!rs.next() || rs.getInt(1) != 1 || rs.getInt(2) != i + 1
                        || !Objects.equals(rs.getString(3), labels[i]))
                    throw new AssertionError("row " + (i + 1));
            if (rs.next()) throw new AssertionError("extra row");
        }
    }

    void verifyDuplicates(int failures) throws SQLException {
        if (ps != null || !db.getAutoCommit() || commits != 3
                || rollbacks != 2 + failures || writes != 13 + failures)
            throw new AssertionError("ambiguous transaction: " + commits + "/" + rollbacks + "/" + writes);
        try (ResultSet rs = peer.executeQuery("SELECT A, B, \"item label\" FROM ITEMS ORDER BY B")) {
            for (int id : new int[]{1, 1, 2})
                if (!rs.next() || rs.getInt(1) != 1 || rs.getInt(2) != id || rs.getString(3) != null)
                    throw new AssertionError("ambiguous write was not rolled back");
            if (rs.next()) throw new AssertionError("extra row");
        }
    }

    String handle(String request) throws SQLException {
        String[] parts = request.split(" ", 3);
        switch (parts[0]) {
            case "getAutoCommit": return Boolean.toString(db.getAutoCommit());
            case "setAutoCommit": db.setAutoCommit(Boolean.parseBoolean(parts[1])); break;
            case "getSQLKeywords": return db.getMetaData().getSQLKeywords();
            case "getIdentifierQuoteString": return db.getMetaData().getIdentifierQuoteString();
            case "prepareStatement":
                if (ps != null || db.getAutoCommit()) throw new AssertionError(request);
                String sql = parts[1] + " " + parts[2];
                switch (sql) {
                    case "SELECT A, B, \"item label\" FROM ITEMS WHERE A = ? AND B = ?":
                    case "INSERT INTO \"order\" (A, B, \"from\") VALUES (?, ?, ?)":
                    case "INSERT INTO ITEMS (A, B, \"item label\") VALUES (?, ?, ?)":
                    case "UPDATE ITEMS SET \"item label\" = ? WHERE A = ? AND B = ? AND \"item label\" IS NULL":
                    case "UPDATE ITEMS SET \"item label\" = ? WHERE A = ? AND B = ? AND \"item label\" = ?":
                    case "DELETE FROM ITEMS WHERE A = ? AND B = ? AND \"item label\" IS NULL":
                        ps = db.prepareStatement(sql);
                        break;
                    default: throw new AssertionError(sql);
                }
                break;
            case "text": ps.setObject(Integer.parseInt(parts[1]), parts[2]); break;
            case "int": ps.setObject(Integer.parseInt(parts[1]), Integer.valueOf(parts[2])); break;
            case "null": ps.setNull(Integer.parseInt(parts[1]), Integer.parseInt(parts[2])); break;
            case "executeQuery":
                try (ResultSet rs = ps.executeQuery()) {
                    if (!rs.next()) throw new AssertionError("missing peer row");
                    String result = rs.getInt(1) + " " + rs.getInt(2) + " " + rs.getString(3);
                    if (rs.next()) throw new AssertionError("duplicate peer row");
                    return result;
                }
            case "executeUpdate":
                writes++;
                try {
                    return Integer.toString(ps.executeUpdate());
                } catch (SQLException e) {
                    if (!"23505".equals(e.getSQLState()) || writes != 10) throw e;
                    return "!" + e.getSQLState();
                }
            case "close": ps.close(); ps = null; break;
            case "setSavepoint": point = db.setSavepoint(); break;
            case "releaseSavepoint":
                // HSQLDB invalidates the point on rollback. Relay the JDBC
                // exception to the guest so its cleanup path handles it.
                try {
                    db.releaseSavepoint(point);
                } catch (SQLException failure) {
                    return "!" + failure.getSQLState();
                } finally {
                    point = null;
                }
                break;
            case "rollbackTo": db.rollback(point); rollbacks++; break;
            case "commit": db.commit(); commits++; break;
            case "rollback": db.rollback(); rollbacks++; break;
            case "concurrent":
                verify(1, 0, 3, null, null, null);
                peer.executeUpdate("UPDATE ITEMS SET \"item label\" = 'peer' WHERE B IN (1,3)");
                break;
            case "restore":
                verify(1, 1, 6, "peer", null, "peer");
                peer.executeUpdate("UPDATE ITEMS SET \"item label\" = NULL WHERE B IN (1,3)");
                break;
            case "no-key":
                verify(2, 2, 10, "first", "O'Brien");
                peer.execute("DROP TABLE ITEMS");
                peer.execute("CREATE TABLE ITEMS (A INTEGER, B INTEGER, \"item label\" VARCHAR(100))");
                break;
            case "after-update":
                verifyDuplicates(1);
                break;
            case "resolution":
                verifyDuplicates(2);
                peer.executeUpdate("DELETE FROM ITEMS WHERE B = 1");
                peer.executeUpdate("INSERT INTO ITEMS VALUES (1,1,NULL)");
                peer.executeUpdate("UPDATE ITEMS SET \"item label\" = 'peer' WHERE B = 2");
                break;
            case "stale":
                verify(3, 5, 16, null, "peer");
                peer.executeUpdate("UPDATE ITEMS SET \"item label\" = 'newer' WHERE B = 2");
                break;
            case "duplicate":
                verify(3, 6, 17, null, "newer");
                peer.executeUpdate("UPDATE ITEMS SET \"item label\" = 'peer' WHERE B = 2");
                peer.executeUpdate("INSERT INTO ITEMS VALUES (1,2,'peer')");
                // Unrelated work by the caller must survive an ambiguous resolution.
                db.setAutoCommit(false);
                try (Statement tx = db.createStatement()) {
                    tx.executeUpdate("UPDATE ITEMS SET \"item label\" = 'caller' WHERE B = 1");
                }
                break;
            case "unique":
                if (db.getAutoCommit()) throw new AssertionError("caller transaction ended");
                db.commit();
                db.setAutoCommit(true);
                if (peer.executeUpdate("DELETE FROM ITEMS WHERE B = 2 AND \"item label\" = 'peer'") != 2)
                    throw new AssertionError("duplicate update was not rolled back");
                peer.executeUpdate("INSERT INTO ITEMS VALUES (1,2,'peer')");
                verify(3, 7, 18, "caller", "peer");
                break;
            case "reserved":
                verify(4, 7, 19, "caller", "resolved");
                peer.execute("CREATE TABLE \"order\" (A INTEGER, B INTEGER, \"from\" VARCHAR(100))");
                break;
            case "done":
                try (ResultSet result = peer.executeQuery("SELECT B FROM \"order\"")) {
                    if (!result.next() || result.getInt(1) != 42 || result.next())
                        throw new AssertionError("quoted reserved word");
                }
                done = true;
                break;
            default: throw new AssertionError(request);
        }
        return "ok";
    }

    public static void main(String[] args) throws Exception {
        String url = "jdbc:" + args[0] + ":mem:rowset";
        try (Connection db = DriverManager.getConnection(url, "SA", "");
             Connection peerDb = DriverManager.getConnection(url, "SA", "");
             Statement peer = peerDb.createStatement()) {
            peer.execute("CREATE TABLE ITEMS (A INTEGER NOT NULL, B INTEGER NOT NULL, "
                    + "\"item label\" VARCHAR(100), PRIMARY KEY(A,B))");
            RowSetJdbcHost host = new RowSetJdbcHost(db, peer);
            Process guest = new ProcessBuilder(args[1], "run", args[2])
                    .redirectError(ProcessBuilder.Redirect.INHERIT).start();
            try (BufferedReader in = guest.inputReader(); PrintWriter out = new PrintWriter(guest.outputWriter(), true)) {
                for (String line; (line = in.readLine()) != null;) out.println(host.handle(line));
                if (guest.waitFor() != 0 || !host.done) throw new AssertionError("incomplete JDBC test");
            } finally {
                if (guest.isAlive()) guest.destroyForcibly();
            }
        }
    }
}
