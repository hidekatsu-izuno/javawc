import jakarta.nosql.*;
import java.time.Duration;
import java.util.*;

// Implementations are generated from the reference JAR, independently of unjw.
public class NoSqlInvocationProbe {
    public static void main(String[] args) {
        Template db = new RecordingTemplate();
        var ttl = Duration.ofSeconds(30);
        var values = List.of("a", "b");
        db.insert("a");
        db.insert("a", ttl);
        db.insert(values);
        db.insert(values, ttl);
        db.update("b");
        db.update(values);
        db.find(String.class, 1);
        db.delete(String.class, 1);
        var from = db.select(String.class);
        var filtered = from.where("a").not().eq(1).and("b").like("x").or("c").gt(2)
                .and("d").gte(3).and("e").lt(4).and("f").lte(5)
                .and("g").between(6, 7).and("h").in(values);
        var ordered = filtered.orderBy("x").asc().orderBy("y").desc();
        System.out.println(ordered.skip(3).limit(4).result());
        System.out.println(ordered.limit(2).skip(1).singleResult());
        System.out.println(from.orderBy("z").asc().stream().findFirst());
        from.limit(1).result();
        from.skip(2).result();
        filtered.limit(1).result();
        filtered.skip(2).result();
        db.delete(String.class).where("a").not().eq(1).and("b").like("x").or("c").gt(2)
                .and("d").gte(3).and("e").lt(4).and("f").lte(5)
                .and("g").between(6, 7).and("h").in(values).execute();
    }
}
