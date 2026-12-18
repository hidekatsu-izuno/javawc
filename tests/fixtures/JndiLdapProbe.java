import javax.naming.InvalidNameException;
import javax.naming.ldap.LdapName;
import javax.naming.ldap.Rdn;
import javax.naming.directory.Attributes;
import java.util.Arrays;
import java.util.Enumeration;

public class JndiLdapProbe {
    public static void main(String[] args) throws Exception {
        LdapName dn = new LdapName("uid=42+cn=Smith\\, Jane, ou=People, dc=example,dc=net");
        System.out.println(dn + " " + dn.size() + " " + dn.hashCode());
        for (Enumeration<String> e = dn.getAll(); e.hasMoreElements();) System.out.println(e.nextElement());
        System.out.println(dn.getPrefix(2) + " " + dn.getSuffix(2));
        System.out.println(dn.startsWith(dn.getPrefix(1)) + " " + dn.endsWith(dn.getSuffix(1)));
        System.out.println(new LdapName(dn.getRdns()).equals(dn));
        System.out.println(dn.startsWith(dn.getRdns()) + " " + dn.endsWith(dn.getRdns()));
        LdapName copy = (LdapName) dn.clone();
        System.out.println(copy.remove(1));
        copy.add(1, dn.getRdn(1));
        System.out.println(copy.compareTo(dn));
        copy.add("o=Org").addAll(dn.getPrefix(1));
        System.out.println(copy);
        LdapName rebuilt = new LdapName("");
        rebuilt.addAll(dn.getRdns());
        System.out.println(rebuilt + " " + rebuilt.equals(dn));
        Rdn r = dn.getRdn(3);
        System.out.println(r.getType() + " " + r.getValue() + " " + r.size());
        Attributes attrs = r.toAttributes();
        System.out.println(attrs.get("UID").get());
        System.out.println(new Rdn(attrs).equals(new Rdn(r)));
        System.out.println(new Rdn("cn", " #a=b "));
        System.out.println(new Rdn("binary", new byte[]{0, 1, -1}));
        System.out.println(Arrays.toString((byte[]) new Rdn("binary=#00ff").getValue()));
        System.out.println(Rdn.escapeValue(" ,;+ # "));
        System.out.println(Rdn.unescapeValue("a\\2cb"));
        System.out.println(Rdn.unescapeValue("\\c3\\a9"));
        System.out.println(Arrays.toString((byte[]) Rdn.unescapeValue("#1234")));
        LdapName quotes = new LdapName("cn=one\"two,ou= \"A,+;B\\\"C\" +uid=7;dc=example");
        System.out.println(quotes.size() + " " + quotes.get(2) + " " + quotes.get(1));
        System.out.println(new Rdn("cn=\"x \"") + "|" + new Rdn("cn=x\\ ") + "|" + new Rdn("cn=x\\\\ "));
        try { new LdapName("cn=\"quoted\"suffix,dc=example"); }
        catch (InvalidNameException ex) { System.out.println("bad suffix"); }
        try { new Rdn("\tcn=value"); }
        catch (InvalidNameException ex) { System.out.println("bad type"); }
        try { new LdapName("cn=bad,malformed"); }
        catch (InvalidNameException ex) { System.out.println("bad name"); }
    }
}
