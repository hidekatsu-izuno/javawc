import java.net.URI;
import java.util.*;

public class OpenJdkLibraryProbe {
    static int failures;

    static void check(int id, boolean ok) {
        if (!ok) failures++;
        System.out.println("JDK-" + id + (ok ? " PASS" : " FAIL"));
    }

    static void roundTrip(String base, String target) {
        URI origin = URI.create(base);
        URI destination = URI.create(target);
        URI relative = origin.relativize(destination);
        if (relative.isAbsolute() || !URI.create(relative.toString()).equals(relative)
                || !origin.resolve(relative).equals(destination))
            throw new AssertionError(base + " + " + relative + " != " + target);
    }

    static void uris() throws Exception {
        URI base = URI.create("http://h/path/to?q#frag");
        check(6920138, base.resolve("").equals(URI.create("http://h/path/to?q"))
                && base.resolve("?new").equals(URI.create("http://h/path/to?new")));
        URI target = URI.create("http://h/path/to/next");
        check(6523089, base.resolve(base.relativize(target)).equals(target));
        check(8051632, URI.create("http://h/%4A/b/").relativize(
                URI.create("http://h/%4a/b/a")).toString().equals("a"));
        URI rel = URI.create("file:/").relativize(URI.create("file:/a:b"));
        check(8022748, !rel.isAbsolute() && URI.create(rel.toString()).equals(rel));
        URI path = new URI(null, null, "a:b", null);
        check(8149517, !path.isAbsolute() && path.getPath().equals("./a:b"));
        check(8140634, "a [b c] d".equals(new URI("custom", "a [b c] d", null).getSchemeSpecificPart()));
        check(6587780, URI.create("http://h/a//b").normalize().getPath().equals("/a//b")
                && URI.create("http://h/a//../b").normalize().getPath().equals("/a/b"));
        roundTrip("http://h/path/to?q", "http://h/path/to");
        roundTrip("http://h/path/?q", "http://h/path/");
        roundTrip("http://h/path/", "http://h/path//a:b?q#end");
        roundTrip("http://h/path/", "http://h/path/a:b");
        roundTrip("http://h/%4A/", "http://h/%4a/a%2Fb");
        roundTrip("http://h/日本", "http://h/日本/語");
        URI scoped = URI.create("http://[fe80::1%eth-0]/?x=[a%20b]");
        if (!scoped.getSchemeSpecificPart().equals("//[fe80::1%eth-0]/?x=[a b]")
                || !base.resolve("#other").toString().equals("http://h/path/to?q#other")
                || !base.resolve("?").toString().equals("http://h/path/to?")
                || !URI.create("http://h/a").relativize(URI.create("http://h/ab")).isAbsolute()
                || !URI.create("http://h/%41/").relativize(URI.create("http://h/A/x")).isAbsolute())
            throw new AssertionError();
    }

    // Model a concurrent source changing after the first size observation,
    // without relying on a particular thread schedule.
    static Collection<Integer> changing(final List<Integer> snapshot) {
        return new AbstractCollection<Integer>() {
            boolean observed;
            public int size() {
                if (observed) return snapshot.size();
                observed = true;
                return 1;
            }
            public Iterator<Integer> iterator() { return snapshot.iterator(); }
            public Object[] toArray() { return snapshot.toArray(); }
        };
    }

    static void lists() {
        List<Integer> list = new ArrayList<Integer>(Arrays.asList(1, 2, 3));
        List<Integer> parent = list.subList(0, 2);
        List<Integer> view = parent.subList(1, 2);
        boolean added = view.addAll(changing(Arrays.asList(4, 5)));
        boolean empty = view.addAll(1, changing(Collections.<Integer>emptyList()));
        check(8401039, added && !empty && view.size() == 3 && view.get(2) == 5
                && parent.size() == 4 && list.equals(Arrays.asList(1, 2, 4, 5, 3)));
    }

    public static void main(String[] args) throws Exception {
        uris();
        lists();
        if (failures != 0) throw new AssertionError(failures);
    }
}
