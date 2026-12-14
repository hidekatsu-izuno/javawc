import javax.naming.*;
import javax.naming.directory.*;

public final class InitialDirContextProbe {
    static final class Directory extends InitialDirContext {
        private Attributes value;
        Directory() throws NamingException { super(true); }
        @Override public Attributes getAttributes(String name, String[] ids) {
            return ids == null ? value : new BasicAttributes(ids[0], name);
        }
        @Override public void bind(String name, Object obj, Attributes attrs) {
            value = attrs;
        }
        @Override public DirContext getSchema(String name) { return this; }
    }

    static final class Client extends InitialDirContext {
        Context provider;
        Client(Context provider) throws NamingException {
            super(true);
            this.provider = provider;
        }
        @Override protected Context getDefaultInitCtx() { return provider; }
    }

    public static void main(String[] args) throws Exception {
        Directory server = new Directory();
        Client client = new Client(server);
        Attributes attrs = client.getAttributes("local", new String[]{"uid"});
        System.out.println(attrs.get("uid").get());
        client.bind("entry", "data", attrs);
        System.out.println(client.getAttributes("entry") == attrs);
        System.out.println(client.getSchema("entry") == server);
        client.provider = new InitialContext();
        try { client.getAttributes("entry"); }
        catch (NotContextException expected) { System.out.println("not directory"); }
        client.provider = null;
        try { client.getAttributes("entry"); }
        catch (NoInitialContextException expected) { System.out.println("no context"); }
        client.close();
    }
}
