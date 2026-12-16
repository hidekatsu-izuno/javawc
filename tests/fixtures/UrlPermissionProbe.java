import java.net.URLPermission;

public class UrlPermissionProbe {
    static void check(String name, String actions) {
        try {
            URLPermission value = new URLPermission(name, actions);
            System.out.println(value.getName());
            System.out.println(value.getActions());
            System.out.println(value.hashCode());
        } catch (IllegalArgumentException ex) {
            System.out.println("invalid");
        }
    }
    public static void main(String[] args) {
        check("HTTPS://User@WWW.Example.org/a?q=1#frag", "post,get:content-type,accept");
        check("http://[::1]:8080/test", "delete");
        check("http://127.0.0.1:80/", "GET:");
        check("https:*", "");
        check("ftp://example.org/path", "*:*");
        check("invalid", "get");
        check("https://*foo.org", "GET");
        check("http://localhost", "get, post");
        check("http://localhost", "GET:a:b");
        URLPermission all = new URLPermission("https:*");
        URLPermission nested = new URLPermission("https://*.example.org:400-500/api/-", "post,get:*");
        URLPermission direct = new URLPermission("https://www.example.org/api/*", "get:accept");
        URLPermission file = new URLPermission("https://WWW.EXAMPLE.ORG:443/api/one", "GET:Accept");
        URLPermission sub = new URLPermission("https://www.example.org/api/one/two", "GET:Accept");
        System.out.println(all.getActions());
        System.out.println(all.implies(nested));
        System.out.println(nested.implies(direct));
        System.out.println(nested.implies(sub));
        System.out.println(direct.implies(file));
        System.out.println(direct.implies(sub));
        System.out.println(file.implies(direct));
        System.out.println(file.equals(new URLPermission("https://www.example.org/api/one", "get:accept")));
        System.out.println(file.equals(null));
        System.out.println(nested.implies(new URLPermission("https://example.org/api/one","GET")));
        System.out.println(nested.implies(new URLPermission("https://a.example.org:501/api/one","GET")));
        System.out.println(nested.implies(new URLPermission("https://a.example.org/api/one","PUT")));
    }
}
