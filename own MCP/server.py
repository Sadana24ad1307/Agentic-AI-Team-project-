
from datetime import datetime
from mcp.server.fastmcp import FastMCP

# Create our own MCP server
mcp = FastMCP("My Personal MCP Server")


@mcp.tool()
def add(a: float, b: float) -> float:
    """Add two numbers."""
    return a + b


@mcp.tool()
def subtract(a: float, b: float) -> float:
    """Subtract the second number from the first."""
    return a - b


@mcp.tool()
def multiply(a: float, b: float) -> float:
    """Multiply two numbers."""
    return a * b


@mcp.tool()
def count_words(text: str) -> int:
    """Count the number of words in a sentence."""
    return len(text.split())


@mcp.tool()
def get_current_datetime() -> str:
    """Get the current date and time."""
    return datetime.now().astimezone().strftime("%d-%m-%Y %I:%M:%S %p %Z")


if __name__ == "__main__":
    mcp.run()
