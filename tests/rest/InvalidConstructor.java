package example;

import jakarta.ws.rs.*;

@Path("invalid-constructor")
public class InvalidConstructor {
    public InvalidConstructor(String unbound) {}
    @GET public String read() { return "unreachable"; }
}
