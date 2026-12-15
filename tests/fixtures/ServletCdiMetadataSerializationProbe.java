package probe;

import jakarta.annotation.PreDestroy;
import jakarta.enterprise.context.Dependent;
import jakarta.enterprise.inject.Disposes;
import jakarta.enterprise.inject.Produces;
import jakarta.enterprise.inject.spi.Bean;
import jakarta.enterprise.inject.spi.BeanManager;
import jakarta.inject.Inject;
import jakarta.inject.Named;
import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.HttpServlet;
import jakarta.servlet.http.HttpServletRequest;
import jakarta.servlet.http.HttpServletResponse;
import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.InvalidObjectException;
import java.io.ObjectInputStream;
import java.io.ObjectOutputStream;
import java.io.Serializable;
import java.lang.reflect.ParameterizedType;

@Dependent
@WebServlet("/")
public class ServletCdiMetadataSerializationProbe extends HttpServlet {
    @Named("managed") @Dependent
    public static class Managed implements Serializable {
        private static final long serialVersionUID = 1L;
        @Inject Bean<Managed> self;
        Bean<Managed> alias;
        int destroyed;
        @PreDestroy void destroy() { destroyed++; }
    }

    public static class Product implements Serializable {
        private static final long serialVersionUID = 1L;
        final Bean<Product> self;
        final Bean<Product> alias;
        int disposed;
        Product(Bean<Product> bean) { self = alias = bean; }
    }

    @Dependent
    public static class Factory {
        @Named("product") @Dependent @Produces
        Product make(Bean<Product> self) { return new Product(self); }
        void dispose(@Disposes Product value) { value.disposed++; }
    }

    @Dependent
    public static class Access implements Serializable {
        private static final long serialVersionUID = 1L;
        @Inject BeanManager manager;
        BeanManager alias;
        @Inject jakarta.enterprise.inject.spi.BeanContainer container;
    }

    @Inject Managed managed;
    @Inject Access access;
    @Inject Product product;
    @Inject BeanManager manager;
    int requests;

    static byte[] encode(Object value) throws IOException {
        var bytes = new ByteArrayOutputStream();
        try (var out = new ObjectOutputStream(bytes)) {
            out.writeObject(value);
        }
        return bytes.toByteArray();
    }

    static Object decode(byte[] bytes) throws IOException {
        try (var in = new ObjectInputStream(new ByteArrayInputStream(bytes))) {
            return in.readObject();
        } catch (ClassNotFoundException e) {
            throw new IOException(e);
        }
    }

    static Object roundTrip(Object value) throws IOException {
        return decode(encode(value));
    }

    // The HTTP runner also checks javawc's deployment-specific encoding.
    void rejectUnknownManager() throws IOException {
        byte[] bytes = encode(access.manager);
        // The sole serial field is the archive selection, a big-endian int.
        bytes[bytes.length - 4] = (byte) 0x80;
        try {
            decode(bytes);
            throw new AssertionError("unknown manager accepted");
        } catch (InvalidObjectException expected) {}
    }

    void rejectUnknownBean() throws IOException {
        byte[] bytes = encode(managed.self);
        String id = "javawc:class:probe/ServletCdiMetadataSerializationProbe$Managed";
        search: for (int i = 0; i <= bytes.length - id.length(); ++i) {
            for (int j = 0; j < id.length(); ++j)
                if (bytes[i + j] != id.charAt(j)) continue search;
            bytes[i + id.length() - 1] = 'X';
            try {
                decode(bytes);
                throw new AssertionError("unknown metadata ID accepted");
            } catch (InvalidObjectException expected) {
                return;
            }
        }
        throw new AssertionError("missing metadata ID");
    }

    void verify(Bean<?> restored, Class<?> owner, Class<?> type, String name) throws IOException {
        Bean<?> declared = manager.resolve(manager.getBeans(type));
        if (restored.getBeanClass() != owner || restored.getScope() != Dependent.class
                || !name.equals(restored.getName()) || !restored.getTypes().contains(type)
                || !declared.equals(restored) || !restored.equals(declared)
                || restored.hashCode() != declared.hashCode())
            throw new AssertionError("metadata " + name);
        if (restored.getInjectionPoints().size() != 1)
            throw new AssertionError("point count " + name);
        for (var site : restored.getInjectionPoints()) {
            var context = manager.createCreationalContext(declared);
            try {
                Object injected = manager.getInjectableReference(site, context);
                Bean<?> resolved = (Bean<?>) roundTrip(injected);
                if (!resolved.equals(declared) || !declared.equals(resolved)
                        || !name.equals(resolved.getName()) || resolved.getBeanClass() != owner)
                    throw new AssertionError("programmatic metadata " + name);
            } finally {
                context.release();
            }
            var signature = (ParameterizedType) site.getType();
            if (!restored.equals(site.getBean()) || site.getMember().getDeclaringClass() != owner
                    || signature.getRawType() != Bean.class || signature.getActualTypeArguments()[0] != type)
                throw new AssertionError("point " + name);
        }
    }

    public String result() throws IOException {
        Bean<?> declared = access.manager.resolve(access.manager.getBeans(Managed.class));
        access.alias = access.manager;
        Access restoredAccess = (Access) roundTrip(access);
        BeanManager reader = restoredAccess.manager;
        if (reader != restoredAccess.alias || !declared.equals(reader.resolve(reader.getBeans("managed"))))
            throw new AssertionError("manager lookup");
        if (!declared.equals(restoredAccess.container.resolve(restoredAccess.container.getBeans(Managed.class))))
            throw new AssertionError("container lookup");
        var lifetime = reader.createCreationalContext(declared);
        Managed value = (Managed) reader.getReference(declared, Managed.class, lifetime);
        if (value.destroyed != 0 || !value.self.equals(declared)) throw new AssertionError("manager create");
        lifetime.release();
        if (value.destroyed != 1) throw new AssertionError("manager release");
        managed.alias = managed.self;
        Managed copy = (Managed) roundTrip(managed);
        if (copy == managed || copy.self != copy.alias) throw new AssertionError("managed alias");
        verify(copy.self, Managed.class, Managed.class, "managed");
        var context = manager.createCreationalContext(copy.self);
        Managed instance = copy.self.create(context);
        if (instance == copy || !instance.self.equals(copy.self) || instance.destroyed != 0)
            throw new AssertionError("create");
        copy.self.destroy(instance, context);
        if (instance.destroyed != 1 || managed.destroyed != 0) throw new AssertionError("destroy");

        Product restored = (Product) roundTrip(product);
        if (restored == product || restored.self != restored.alias) throw new AssertionError("product alias");
        verify(restored.self, Factory.class, Product.class, "product");
        var owner = manager.createCreationalContext(restored.self);
        Product produced = restored.self.create(owner);
        if (produced == restored || !produced.self.equals(restored.self) || produced.disposed != 0)
            throw new AssertionError("produce");
        restored.self.destroy(produced, owner);
        if (produced.disposed != 1 || product.disposed != 0) throw new AssertionError("dispose");
        return "metadata serialization " + ++requests;
    }

    @Override protected void doGet(HttpServletRequest req, HttpServletResponse res) throws IOException {
        rejectUnknownBean();
        rejectUnknownManager();
        res.getWriter().println(result());
    }
}
