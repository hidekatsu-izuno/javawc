import example.Books;
import jakarta.ws.rs.ext.ExceptionMapper;

// Jersey 4.0.0 cannot infer StockMapper's exception type through ServiceMapper.
// Only the OpenJDK reference process needs explicit registration metadata.
// The inherited toResponse methods still come from the WAR classes.
public final class MapperTypes {
    public static class Stock extends Books.StockMapper
            implements ExceptionMapper<Books.StockFailure> {}
    public static class State extends Books.StateMapper
            implements ExceptionMapper<IllegalStateException> {}
}
