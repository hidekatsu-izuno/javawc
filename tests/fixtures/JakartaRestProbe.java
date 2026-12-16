import jakarta.ws.rs.*;
import jakarta.ws.rs.ext.Provider;
import java.lang.annotation.*;
import java.lang.reflect.Method;

@Path("/books")
@Consumes
@Produces({"application/json", "text/plain"})
public class JakartaRestProbe {
    @HttpMethod("SEARCH")
    @Retention(RetentionPolicy.RUNTIME)
    @Target(ElementType.METHOD)
    public @interface Search {}

    public static class Catalog extends JakartaRestProbe {}

    @Provider
    @ConstrainedTo(RuntimeType.SERVER)
    public static class BooksProvider {}

    @GET @Path("/{id}")
    public String book(@PathParam("id") String id) { return id; }

    @Search
    public void search() {}

    public static void main(String[] args) throws Exception {
        if (args.length > 0 && Class.forName(args[0]) != Path.class) {
            throw new AssertionError("Wrong REST Path class");
        }
        Class<JakartaRestProbe> type = JakartaRestProbe.class;
        System.out.println(type.getAnnotation(Path.class).value());
        System.out.println(type.getAnnotation(Consumes.class).value()[0]);
        System.out.println(type.getAnnotation(Produces.class).value()[1]);
        System.out.println(Catalog.class.getAnnotation(Produces.class).value()[0]);
        System.out.println(Catalog.class.getAnnotation(Consumes.class).value()[0]);
        System.out.println(Catalog.class.getAnnotation(Path.class) == null);
        Method book = type.getMethod("book", String.class);
        System.out.println(book.isAnnotationPresent(GET.class));
        System.out.println(book.getAnnotation(Path.class).value());
        System.out.println(((PathParam) book.getParameterAnnotations()[0][0]).value());
        System.out.println(GET.class.getAnnotation(HttpMethod.class).value());
        System.out.println(PATCH.class.getAnnotation(HttpMethod.class).value());
        System.out.println(type.getMethod("search").isAnnotationPresent(Search.class));
        System.out.println(Search.class.getAnnotation(HttpMethod.class).value());
        System.out.println(BooksProvider.class.isAnnotationPresent(Provider.class));
        System.out.println(BooksProvider.class.getAnnotation(ConstrainedTo.class).value().name());
        System.out.println(RuntimeType.values()[0].name());
    }
}
