import java.nio.charset.Charset;
import java.util.Map;
import java.util.TreeSet;

public class CharsetInventoryProbe {
    public static void main(String[] args) {
        for (Map.Entry<String, Charset> entry : Charset.availableCharsets().entrySet()) {
            Charset cs = entry.getValue();
            if (!entry.getKey().equals(cs.name()) || Charset.forName(cs.name()) != cs)
                throw new AssertionError(entry.getKey());
            TreeSet<String> aliases = new TreeSet<>(cs.aliases());
            for (String alias : aliases) {
                if (Charset.forName(alias) != cs) throw new AssertionError(alias);
            }
            System.out.println(cs.name()+" "+cs.canEncode()+" "+aliases);
        }
    }
}
