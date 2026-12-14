
import os
import json
import asyncio

from openai import OpenAI
from mcp import ClientSession, StdioServerParameters
from mcp.client.stdio import stdio_client

client = OpenAI(
    api_key=os.environ["OPENROUTER_API_KEY"],
    base_url="https://openrouter.ai/api/v1"
)

MODEL = "openrouter/auto"


async def main():
    server = StdioServerParameters(
        command="py",
        args=["server.py"],
        cwd=os.getcwd()
    )

    async with stdio_client(server) as (read, write):
        async with ClientSession(read, write) as session:
            await session.initialize()

            result = await session.list_tools()

            tools = [
                {
                    "type": "function",
                    "function": {
                        "name": tool.name,
                        "description": tool.description or "",
                        "parameters": tool.inputSchema
                    }
                }
                for tool in result.tools
            ]

            print("\nMy Personal AI Agent is ready!")
            print("Type 'exit' to stop.\n")

            while True:
                question = input("You: ")

                if question.lower() == "exit":
                    break

                messages = [
                    {"role": "user", "content": question}
                ]

                for _ in range(5):
                    response = client.chat.completions.create(
                        model=MODEL,
                        messages=messages,
                        tools=tools,
                        tool_choice="auto",
                        max_tokens=1000
                    )

                    reply = response.choices[0].message
                    messages.append(reply)

                    if not reply.tool_calls:
                        print("\nAI Agent:", reply.content)
                        break

                    for call in reply.tool_calls:
                        name = call.function.name
                        arguments = json.loads(
                            call.function.arguments
                        )

                        print(f"\nCalling MCP tool: {name}")

                        tool_result = await session.call_tool(
                            name,
                            arguments=arguments
                        )

                        output = "\n".join(
                            item.text
                            for item in tool_result.content
                            if hasattr(item, "text")
                        )

                        messages.append({
                            "role": "tool",
                            "tool_call_id": call.id,
                            "content": output
                        })


if __name__ == "__main__":
    asyncio.run(main())
