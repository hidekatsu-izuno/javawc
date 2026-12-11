import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.lang.reflect.Method;

public final class LinkedDependencyProbe {
    public static final class Token {
        public final int number;

        public Token(int number) {
            this.number = number;
        }
    }

    public static final class ArchiveService {
        public static final Token TOKEN = new Token(10);
        public static int counter = 40;
        static { System.out.println("initializing archive service"); }

        public static Token increment(int delta) {
            counter += delta;
            return TOKEN;
        }
    }

    public static final class ColdService {
        public static int initializations;
        static { initializations++; }

        public static Token create(int number) {
            return new Token(number);
        }
    }

    private static final class Loader extends ClassLoader {
        @Override
        protected Class<?> findClass(String name) throws ClassNotFoundException {
            if (name.equals("LinkedDependencyRejected")) {
                throw new UnsupportedClassVersionError("loader rejected dependency");
            }
            try (InputStream source = LinkedDependencyProbe.class.getResourceAsStream("/" + name + ".bin")) {
                if (source == null) throw new ClassNotFoundException(name);
                ByteArrayOutputStream bytes = new ByteArrayOutputStream();
                byte[] buffer = new byte[4096];
                int count;
                while ((count = source.read(buffer)) != -1) bytes.write(buffer, 0, count);
                byte[] classfile = bytes.toByteArray();
                return defineClass(name, classfile, 0, classfile.length);
            } catch (IOException failure) {
                throw new ClassNotFoundException(name, failure);
            }
        }
    }

    public static void main(String[] args) throws Exception {
        Loader first = new Loader();
        Class<?> provider = first.loadClass("LinkedDependencyProvider");
        Method touch = provider.getMethod("touch", boolean.class);
        System.out.println("branch skipped:" + touch.invoke(null, false));
        System.out.println("missing dependency:" + provider.getMethod("missing").invoke(null));
        System.out.println("custom loader error:" + provider.getMethod("rejected").invoke(null));
        System.out.println("archive mirror:" + (provider.getMethod("archiveType").invoke(null) == ArchiveService.class));
        System.out.println("archive state:" + ArchiveService.counter);
        Object token = touch.invoke(null, true);
        System.out.println("shared token:" + (token == ArchiveService.TOKEN) + ":" + ((Token) token).number);
        System.out.println("shared state:" + ArchiveService.counter + ":" + provider.getMethod("counter").invoke(null));
        Token created = (Token) provider.getMethod("create", int.class).invoke(null, 25);
        System.out.println("first initialization from dynamic:" + (created.getClass() == Token.class)
                + ":" + created.number + ":" + ColdService.initializations);
        Method next = provider.getMethod("peer");
        System.out.println("first peer:" + next.invoke(null) + ":" + next.invoke(null));
        Loader second = new Loader();
        Class<?> other = second.loadClass("LinkedDependencyProvider");
        System.out.println("second peer:" + other.getMethod("peer").invoke(null) + ":" + next.invoke(null));
        System.out.println("different peers:" + (first.loadClass("LinkedDependencyPeer") != second.loadClass("LinkedDependencyPeer")));
    }
}
