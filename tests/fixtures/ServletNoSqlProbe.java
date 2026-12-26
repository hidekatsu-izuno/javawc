package probe;

import jakarta.enterprise.context.Dependent;
import jakarta.enterprise.inject.Produces;
import jakarta.inject.Inject;
import jakarta.inject.Qualifier;
import jakarta.nosql.*;
import jakarta.servlet.annotation.WebServlet;
import jakarta.servlet.http.*;
import java.io.IOException;
import java.lang.annotation.Retention;
import java.lang.annotation.RetentionPolicy;
import java.time.Duration;
import java.util.Optional;

@WebServlet("/")
@Dependent
public class ServletNoSqlProbe extends HttpServlet {
    @Qualifier @Retention(RetentionPolicy.RUNTIME)
    public @interface Archive {}

    @Entity("orders")
    public static class Order {
        @Id public String key;
        @Column @Convert(Cents.class) public int cost;
    }

    public static class Cents implements AttributeConverter<Integer, String> {
        public String convertToDatabaseColumn(Integer value) { return "c" + value; }
        public Integer convertToEntityAttribute(String value) { return Integer.valueOf(value.substring(1)); }
    }

    @Embeddable public static class Detail {}

    @Dependent
    public static class Providers {
        @Produces Template primary() { return new Store("primary"); }
        @Produces @Archive Template history() { return new Store("archive"); }
    }

    // The provider owns the semantics. The container supplies only the API.
    public static class Store implements Template {
        private final String name;
        private Object value;
        Store(String name) { this.name = name; }
        public <T> T insert(T entity) { value = entity; return entity; }
        public <T> T insert(T entity, Duration ttl) {
            if (ttl.getSeconds() != 60) throw new MappingException("ttl");
            return insert(entity);
        }
        public <T> Iterable<T> insert(Iterable<T> entities) { throw new UnsupportedOperationException(); }
        public <T> Iterable<T> insert(Iterable<T> entities, Duration ttl) { throw new UnsupportedOperationException(); }
        public <T> T update(T entity) { return insert(entity); }
        public <T> Iterable<T> update(Iterable<T> entities) { throw new UnsupportedOperationException(); }
        public <T, K> Optional<T> find(Class<T> type, K key) {
            return Optional.ofNullable(type.cast(value));
        }
        public <T, K> void delete(Class<T> type, K key) { value = null; }
        public <T> QueryMapper.MapperFrom select(Class<T> type) { throw new UnsupportedOperationException(); }
        public <T> QueryMapper.MapperDeleteFrom delete(Class<T> type) { throw new UnsupportedOperationException(); }
        public String toString() { return name; }
    }

    @Inject Template primary;
    @Inject @Archive Template archive;

    public String result() throws Exception {
        Order order = new Order();
        order.key = "42";
        order.cost = 17;
        primary.insert(order, Duration.ofSeconds(60));
        if (archive.find(Order.class, order.key).isPresent()) throw new AssertionError();
        Order saved = primary.find(Order.class, order.key).get();
        primary.delete(Order.class, order.key);
        if (primary.find(Order.class, order.key).isPresent()) throw new AssertionError();
        String error;
        try {
            archive.insert(order, Duration.ofSeconds(1));
            throw new AssertionError();
        } catch (NoSQLException expected) {
            error = expected.getMessage();
        }
        AttributeConverter<Integer, String> converter = new Cents();
        var field = Order.class.getField("cost");
        if (field.getAnnotation(Convert.class).value() != Cents.class) throw new AssertionError();
        if (!field.getAnnotation(Column.class).udt().isEmpty()) throw new AssertionError();
        return primary + "/" + archive + "/" + Order.class.getAnnotation(Entity.class).value()
            + "/" + Order.class.getField("key").getAnnotation(Id.class).value()
            + "/" + converter.convertToDatabaseColumn(saved.cost) + "/" + error
            + "/" + Detail.class.getAnnotation(Embeddable.class).value().name()
            + "/" + QueryMapper.MapperQueryBuild.class.isAssignableFrom(QueryMapper.MapperFrom.class);
    }

    @Override protected void doGet(HttpServletRequest req, HttpServletResponse res) throws IOException {
        try { res.getWriter().println(result()); }
        catch (Exception e) { throw new IOException(e); }
    }
}
