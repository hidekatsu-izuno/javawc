import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.net.URL;
import java.nio.ByteBuffer;
import java.security.AllPermission;
import java.security.CodeSource;
import java.security.Permission;
import java.security.PermissionCollection;
import java.security.Permissions;
import java.security.SecureClassLoader;
import java.security.cert.Certificate;
import java.util.Enumeration;

public final class SecureClassLoaderProbe {
    private static final class Loader extends SecureClassLoader {
        int permissionRequests;

        Class<?> bytes(String name, byte[] content, CodeSource source) {
            byte[] padded = new byte[content.length + 4];
            System.arraycopy(content, 0, padded, 2, content.length);
            return defineClass(name, padded, 2, content.length, source);
        }

        Class<?> buffer(String name, ByteBuffer content, CodeSource source) {
            return defineClass(name, content, source);
        }

        @Override protected PermissionCollection getPermissions(CodeSource source) {
            permissionRequests++;
            PermissionCollection permissions = super.getPermissions(source);
            permissions.add(new RuntimePermission("probe.defined"));
            return permissions;
        }
    }

    public static final class ArrayDefined {
        public static int result() { return 37; }
    }
    public static final class BufferDefined {}
    public static final class FragmentDefined {}
    public static final class DefaultDomain {}

    private static final class PrefixPermission extends Permission {
        PrefixPermission(String name) { super(name); }
        @Override public boolean implies(Permission other) {
            return other instanceof PrefixPermission && other.getName().startsWith(getName());
        }
        @Override public boolean equals(Object other) {
            return other instanceof PrefixPermission && getName().equals(((PrefixPermission) other).getName());
        }
        @Override public int hashCode() { return getName().hashCode(); }
        @Override public String getActions() { return ""; }
    }

    public static void main(String[] args) throws Exception {
        boolean raw = args.length > 0 && args[0].equals("raw");
        Loader loader = new Loader();
        CodeSource original = source("file:/archive.jar#original");
        CodeSource second = source("file:/archive.jar#original");
        CodeSource fragment = source("file:/archive.jar#different");
        String firstName = ArrayDefined.class.getName();
        String bufferName = BufferDefined.class.getName();
        String fragmentName = FragmentDefined.class.getName();
        Class<?> first = loader.bytes(firstName, bytes(firstName, raw), original);
        ByteBuffer buffer = ByteBuffer.wrap(bytes(bufferName, raw));
        Class<?> next = loader.buffer(bufferName, buffer, second);
        Class<?> different = loader.bytes(fragmentName, bytes(fragmentName, raw), fragment);
        System.out.println((first.getClassLoader() == loader) + ":" + (first != ArrayDefined.class));
        System.out.println(first.getMethod("result").invoke(null));
        System.out.println(first.getProtectionDomain().getCodeSource() == original);
        System.out.println((first.getProtectionDomain() == next.getProtectionDomain()) + ":" + buffer.position());
        System.out.println((first.getProtectionDomain() == different.getProtectionDomain()) + ":" + loader.permissionRequests);
        System.out.println(first.getProtectionDomain().getPermissions().getClass().getName());
        System.out.println(first.getProtectionDomain().getPermissions().isReadOnly() + ":" +
            first.getProtectionDomain().getPermissions().implies(new RuntimePermission("probe.defined")));
        String defaultName = DefaultDomain.class.getName();
        Class<?> withDefault = loader.bytes(defaultName, bytes(defaultName, raw), null);
        System.out.println((withDefault.getClassLoader() == loader) + ":" +
            (withDefault.getProtectionDomain().getCodeSource().getLocation() == null));

        Permissions group = new Permissions();
        group.add(new RuntimePermission("probe.*"));
        group.add(new PrefixPermission("name."));
        System.out.println(group.implies(new RuntimePermission("probe.read")) + ":" +
            group.implies(new RuntimePermission("other.read")) + ":" +
            group.implies(new PrefixPermission("name.child")) + ":" +
            group.implies(new PrefixPermission("unmatched")));
        Enumeration<Permission> elements = group.elements();
        int count = 0;
        while (elements.hasMoreElements()) { elements.nextElement(); count++; }
        System.out.println(count);
        AllPermission all = new AllPermission("ignored", "ignored");
        System.out.println(all.getName() + ":" + all.getActions() + ":" + all.equals(new AllPermission()));
        group.add(all);
        System.out.println(group.implies(new RuntimePermission("other.read")) + ":" + group.implies(null));
        group.setReadOnly();
        try {
            group.add(null);
        } catch (SecurityException expected) {
            System.out.println(expected.getMessage());
        }
    }

    private static CodeSource source(String location) throws Exception {
        return new CodeSource(new URL(location), (Certificate[]) null);
    }

    private static byte[] bytes(String name, boolean raw) throws IOException {
        String extension = raw ? ".class.bin" : ".class";
        try (InputStream stream = SecureClassLoaderProbe.class.getResourceAsStream("/" + name.replace('.', '/') + extension)) {
            ByteArrayOutputStream output = new ByteArrayOutputStream();
            byte[] chunk = new byte[256];
            int n;
            while ((n = stream.read(chunk)) >= 0) output.write(chunk, 0, n);
            return output.toByteArray();
        }
    }
}
