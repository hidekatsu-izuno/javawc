import java.io.IOException;

public final class AlternateMainLoader extends ClassLoader {
    public AlternateMainLoader(ClassLoader parent) { super(parent); }

    @Override
    public Class<?> loadClass(String name) throws ClassNotFoundException {
        if (!"Entry".equals(name)) return super.loadClass(name);
        Class<?> loaded = findLoadedClass(name);
        if (loaded != null) return loaded;
        try (var in = getParent().getResourceAsStream("alternate.bin")) {
            if (in == null) throw new ClassNotFoundException(name);
            byte[] bytes = in.readAllBytes();
            return defineClass(name, bytes, 0, bytes.length);
        } catch (IOException e) {
            throw new ClassNotFoundException(name, e);
        }
    }
}
