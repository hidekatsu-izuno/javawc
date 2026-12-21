import jakarta.ws.rs.core.AbstractMultivaluedMap;
import jakarta.ws.rs.core.Form;
import jakarta.ws.rs.core.MultivaluedHashMap;
import jakarta.ws.rs.core.MultivaluedMap;
import java.util.*;

public class RestMapProbe {
    static final class Nulls extends AbstractMultivaluedMap<String,String> {
        Nulls() { super(new LinkedHashMap<>()); }
        protected void addNull(List<String> values) { values.add("last"); }
        protected void addFirstNull(List<String> values) { values.add(0, "first"); }
        boolean backing() { return store.get("k") == getValues("k"); }
    }
    public static void main(String[] args) {
        MultivaluedMap<String,String> m = new MultivaluedHashMap<>(8, 0.5f);
        m.addAll("x", "two", null, "three");
        m.addFirst("x", "one");
        m.addAll("x", Arrays.asList("four", null));
        m.addAll("absent", Collections.emptyList());
        System.out.println(m.get("x") + ":" + m.getFirst("x") + ":" + m.containsKey("absent"));
        MultivaluedMap<String,String> copy = new MultivaluedHashMap<>(m);
        Collections.reverse(copy.get("x"));
        System.out.println(m.equalsIgnoreValueOrder(copy) + ":" + m.equals(copy));
        List<String> values = m.get("x");
        m.putSingle("x", "single");
        System.out.println(values + ":" + copy.get("x") + ":" + m.equalsIgnoreValueOrder(copy));
        Map<String,List<String>> view = m;
        view.put("y", Arrays.asList("abc"));
        System.out.println(m.getFirst("y") + ":" + view.remove("y"));
        m.add("empty", null);
        System.out.println(m.getFirst("empty") + ":" + m.containsKey("empty"));
        m.clear();
        System.out.println(m.isEmpty());
        Nulls n = new Nulls();
        n.addAll("k", "middle", null);
        n.addFirst("k", null);
        System.out.println(n.get("k") + ":" + n.backing());
        Form form = new Form("b", "1").param("a", "2").param("b", "3");
        System.out.println(form.asMap());
        System.out.println(new Form(n).param("k", "v").asMap() == n);
        Map<String,String> source = Collections.singletonMap("only", "v");
        System.out.println(new MultivaluedHashMap<String,String>(source).get("only"));
    }
}
