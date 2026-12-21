import java.net.URI;
import java.util.Date;
import jakarta.ws.rs.*;
import jakarta.ws.rs.client.ResponseProcessingException;
import jakarta.ws.rs.core.*;

public class RestExceptionsProbe {
    static void show(WebApplicationException error) {
        System.out.println(error.getResponse().getStatus() + ":" + error.getMessage()
                + ":" + (error instanceof ClientErrorException)
                + ":" + (error instanceof ServerErrorException));
    }
    public static void main(String[] args) throws Exception {
        Throwable cause = new IllegalStateException("cause");
        Response response = Response.status(404).entity("body").build();
        try {
            throw new NotFoundException("missing", response, cause);
        } catch (ClientErrorException ex) {
            show(ex);
            System.out.println((ex.getResponse() == response) + ":" + (ex.getCause() == cause));
        }
        show(new WebApplicationException((Response) null));
        show(new BadRequestException());
        show(new ForbiddenException());
        show(new NotAcceptableException());
        show(new NotSupportedException("unsupported"));
        show(new InternalServerErrorException(cause));
        show(new ClientErrorException(Response.Status.CONFLICT));
        show(new ServerErrorException(502));
        try {
            new BadRequestException(response);
            throw new AssertionError();
        } catch (IllegalArgumentException expected) {
            System.out.println("status mismatch");
        }
        try {
            new ClientErrorException(500);
            throw new AssertionError();
        } catch (IllegalArgumentException expected) {
            System.out.println("family mismatch");
        }
        RedirectionException redirect = new RedirectionException(303, URI.create("https://example.org/path"));
        System.out.println(redirect.getLocation());
        NotAuthorizedException auth = new NotAuthorizedException((Object) "Basic", "Bearer");
        System.out.println(auth.getChallenges());
        try {
            auth.getChallenges().clear();
            throw new AssertionError();
        } catch (UnsupportedOperationException expected) {
            System.out.println("immutable");
        }
        NotAllowedException allowed = new NotAllowedException("GET", new String[]{"PUT", "GET"});
        System.out.println(allowed.getResponse().getAllowedMethods().contains("PUT")
                + ":" + allowed.getResponse().getAllowedMethods().size());
        ServiceUnavailableException retry = new ServiceUnavailableException(31L);
        System.out.println(retry.hasRetryAfter() + ":" + retry.getRetryTime(new Date(100)).getTime());
        System.out.println(new ServiceUnavailableException().getRetryTime(new Date(0)) == null);
        Response timed = Response.status(503).header("Retry-After", "Sun, 06 Nov 1994 08:49:37 GMT").build();
        System.out.println(new ServiceUnavailableException(timed).getRetryTime(new Date(0)).getTime());
        try {
            throw new ResponseProcessingException(response, "decode", cause);
        } catch (ProcessingException ex) {
            System.out.println(ex.getMessage() + ":" + (ex.getCause() == cause)
                    + ":" + (((ResponseProcessingException) ex).getResponse() == response));
        }
        System.out.println(new ProcessingException(cause).getMessage());
        System.out.println(new UriBuilderException("uri").getMessage());
        try {
            throw new NoContentException("empty", cause);
        } catch (java.io.IOException e) {
            System.out.println(e.getMessage() + ":" + (e.getCause() == cause));
        }
    }
}
