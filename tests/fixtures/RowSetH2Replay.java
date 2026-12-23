import java.nio.file.Files;
import java.nio.file.Paths;
import java.sql.*;
import java.util.List;

// Replay the SQL captured from the guest with an independent JDBC driver.
public class RowSetH2Replay {
    public static void main(String[] args) throws Exception {
        List<String> sql = Files.readAllLines(Paths.get(args[0]));
        Object[][] bindings = {{7,8,"old"}, {"new",7,8,"old"}, {7,8,"new"}};
        try (Connection db = DriverManager.getConnection("jdbc:h2:mem:replay");
             Statement st = db.createStatement()) {
            st.execute("CREATE SCHEMA \"販売\"");
            st.execute("CREATE TABLE \"販売\".\"Order Items\" (A INT, \"line-no\" INT, \"表示 名\" VARCHAR)");
            for (int i=0; i<bindings.length; i++) {
                try (PreparedStatement ps = db.prepareStatement(sql.get(i))) {
                    for (int j=0; j<bindings[i].length; j++) ps.setObject(j+1, bindings[i][j]);
                    if (ps.executeUpdate() != 1) throw new AssertionError(sql.get(i));
                }
            }
        }
    }
}
