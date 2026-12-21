package example;

import jakarta.ws.rs.core.Response;
import jakarta.ws.rs.ext.ExceptionMapper;
import jakarta.ws.rs.ext.Provider;

@Provider
public class RawMapper<T extends Throwable> implements ExceptionMapper<T> {
    public Response toResponse(T error) { return Response.serverError().build(); }
}
